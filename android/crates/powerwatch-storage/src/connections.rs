//! Connection forecasts use separate history keys under the same saved address.
use crate::{Result, StorageError, Store, address_key, decode, encode};
use chrono::{DateTime, TimeDelta, Utc};
use powerwatch_core::{model::ScheduleSnapshot, session::SavedAddress};
use rusqlite::params;
impl Store {
    /// Shared commit path for foreground/manual and background checks.
    pub fn ingest_connections(
        &mut self,
        id: &str,
        snapshots: Vec<ScheduleSnapshot>,
        now: DateTime<Utc>,
        interval: u16,
    ) -> Result<Option<ScheduleSnapshot>> {
        if let Some(snapshot) = snapshots.first() {
            self.observe_connection_metadata(id, snapshot, now)?;
        }
        let active = self
            .load_book()?
            .get(id)
            .map_err(|_| StorageError::AddressMissing)?
            .clone();
        let active_key = address_key(&active);
        let mut preferences = self.notification_preferences()?;
        preferences.enabled
            &= active.notifications_enabled && active.connection_available();
        let mut result = None;
        for mut snapshot in snapshots {
            let key = self.register_connection(id, &mut snapshot)?;
            let plans = if key == active_key {
                Some(
                    powerwatch_notifications::plan_with_reference(
                            &key,
                            id,
                            &snapshot,
                            self.cached(&key)?.as_ref(),
                            self.notification_reference(&key)?.as_ref(),
                            now,
                            interval,
                            &preferences,
                        )
                        .map_err(|_| StorageError::Schema)?,
                )
            } else {
                None
            };
            self.ingest_with_plans(&key, snapshot.clone(), now, plans.as_deref())?;
            if key == active_key {
                result = Some(snapshot);
            }
        }
        Ok(result)
    }
    /// Changing the visible line is a local operation: retire the old outbox,
    /// rebuild reminders from this line's cache, and retain every line's archive.
    pub fn select_connection(
        &mut self,
        id: &str,
        code: &str,
        now: DateTime<Utc>,
    ) -> Result<powerwatch_core::session::SessionState> {
        let mut book = self.load_book()?;
        let old_key = address_key(
            book.get(id).map_err(|_| StorageError::AddressMissing)?,
        );
        book.select_connection(id, code).map_err(|_| StorageError::Schema)?;
        let saved = book.get(id).map_err(|_| StorageError::AddressMissing)?;
        let key = address_key(saved);
        let mut preferences = self.notification_preferences()?;
        preferences.enabled &= saved.notifications_enabled;
        let plans = self
            .cached(&key)?
            .map(|snapshot| {
                powerwatch_notifications::plan_snapshot(
                    &key,
                    id,
                    &snapshot,
                    Some(&snapshot),
                    now,
                    book.state().check_interval_minutes,
                    &preferences,
                )
            })
            .transpose()
            .map_err(|_| StorageError::Schema)?;
        self.save_book(&book)?;
        if old_key != key {
            self.conn
                .execute(
                    "INSERT OR REPLACE INTO poll_state(address_key,due_at,failures,last_attempt,last_success,error_code) SELECT ?1,due_at,failures,last_attempt,last_success,error_code FROM poll_state WHERE address_key=?2",
                    params![key, old_key],
                )?;
        }
        self.cancel_invalid_notification_plans(now)?;
        if let Some(plans) = plans {
            self.replace_notification_plans(&key, &plans, now)?;
        }
        Ok(book.state())
    }
    pub fn connection_contexts(
        &self,
        saved: &SavedAddress,
        now: DateTime<Utc>,
    ) -> Result<Vec<ScheduleSnapshot>> {
        let keys = self
            .conn
            .prepare("SELECT key FROM addresses WHERE local_id=?1 AND source_id=?2")?
            .query_map(
                params![saved.id, saved.address.id],
                |row| { row.get::<_, String>(0) },
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut result = Vec::new();
        for key in keys {
            if let Some(snapshot) = self.forecast_context(&key, now)? {
                result.push(snapshot);
            }
        }
        Ok(result)
    }
    pub fn observe_connection_metadata(
        &mut self,
        id: &str,
        snapshot: &ScheduleSnapshot,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let Some(check) = snapshot
            .address_check
            .as_ref()
            .filter(|check| {
                !check.connections.is_empty()
                    && check.evidence.usable_at(now, TimeDelta::minutes(45))
                    && check.evidence.provider.kind
                        == powerwatch_core::grid::ProviderKind::Operator
            }) else {
            return Ok(());
        };
        let mut book = self.load_book()?;
        let saved = book.get(id).map_err(|_| StorageError::AddressMissing)?;
        let details = saved.address.details.as_ref().ok_or(StorageError::Schema)?;
        let operator = details
            .operator
            .as_ref()
            .or_else(|| details.selection.as_ref().map(|s| &s.operator))
            .ok_or(StorageError::Schema)?;
        if saved.address.id != snapshot.address.id
            || snapshot
                .address
                .details
                .as_ref()
                .is_none_or(|d| {
                    d.normalized != details.normalized
                        || d.settlement_katottg != details.settlement_katottg
                }) || check.binding.provider_id != check.evidence.provider.id
            || check.catalog.provider_id != check.binding.provider_id
            || check.binding.checked_at > now
            || check.evidence.scope
                != (powerwatch_core::grid::SourceScope::Address {
                    operator_id: operator.id.clone(),
                    source_id: check.binding.source_id.clone(),
                }) || check.connections.iter().any(|q| q.operator_id != operator.id)
        {
            return Err(StorageError::AddressMissing);
        }
        book.observe_connections(id, &check.connections)
            .map_err(|_| StorageError::Schema)?;
        self.save_book(&book)
    }
    /// Inactive connections stay out of the address book and polling queue, but
    /// retain their own cache/archive. Deleting the address purges every line.
    pub fn register_connection(
        &self,
        id: &str,
        snapshot: &mut ScheduleSnapshot,
    ) -> Result<String> {
        let book = self.load_book()?;
        let parent = book.get(id).map_err(|_| StorageError::AddressMissing)?;
        if parent.address.id != snapshot.address.id
            || parent.address.provider_id != snapshot.provider_id
        {
            return Err(StorageError::AddressMissing);
        }
        if let (Some(parent), Some(details)) = (
            &parent.address.details,
            &mut snapshot.address.details,
        ) {
            if parent.normalized != details.normalized
                || parent.settlement_katottg != details.settlement_katottg
            {
                return Err(StorageError::Schema);
            }
            details.connections = parent.connections.clone();
            details.base_connection = parent.base_connection.clone();
        }
        snapshot.address.label = parent.address.label.clone();
        let mut projected = parent.clone();
        projected.address = snapshot.address.clone();
        let key = address_key(&projected);
        let retired = key != address_key(parent);
        self.conn
            .execute(
                "INSERT INTO addresses(key,local_id,provider_id,source_id,address_json,retired) VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(key) DO NOTHING",
                params![
                    key, id, snapshot.provider_id, snapshot.address.id, encode(& snapshot
                    .address) ?, retired
                ],
            )?;
        Ok(key)
    }
    pub fn cached_connections(&self, id: &str) -> Result<Vec<ScheduleSnapshot>> {
        self.conn
            .prepare(
                "SELECT s.snapshot_json FROM latest_snapshots s JOIN addresses a ON a.key=s.address_key WHERE a.local_id=?1",
            )?
            .query_map([id], |row| row.get::<_, String>(0))?
            .map(|row| decode(&row?))
            .collect()
    }
}
