//! Device-only, operator-verified additions to the immutable geographic catalog.
use crate::{Result, StorageError, Store};
use chrono::{DateTime, TimeDelta, Utc};
use powerwatch_core::{
    grid::{AddressInput, AddressVerification},
    model::CatalogEntry,
};
use rusqlite::params;
impl Store {
    pub fn local_house_street(
        &self,
        settlement: &str,
        street: &str,
        house: &str,
    ) -> Result<Option<String>> {
        let values = self
            .conn
            .prepare(
                "SELECT DISTINCT street_id FROM local_address_catalog WHERE settlement_id=?1 AND street_norm=?2 AND house_id=?3 LIMIT 2",
            )?
            .query_map(
                params![settlement, street.trim().to_lowercase(), house],
                |row| row.get::<_, String>(0),
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok((values.len() == 1).then(|| values[0].clone()))
    }
    /// Verification is constructed by a provider in Rust, never accepted from IPC.
    pub fn remember_address(
        &self,
        oblast: &str,
        settlement: &str,
        input: &AddressInput,
        verified: &AddressVerification,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let normalized = input.normalized()?;
        if oblast.is_empty() || settlement.is_empty()
            || !verified.operator.oblast_ids.iter().any(|id| id == oblast)
            || verified.catalog.provider_id != verified.binding.provider_id
            || verified.binding.source_id.is_empty()
            || verified.catalog.street_id.is_empty()
            || verified.catalog.house_id.is_empty() || verified.binding.checked_at > now
            || now - verified.binding.checked_at > TimeDelta::minutes(45)
        {
            return Err(StorageError::Schema);
        }
        let key = serde_json::to_string(
            &(
                oblast,
                settlement,
                &verified.operator.id,
                &verified.catalog.provider_id,
                &verified.catalog.street_id,
                &verified.catalog.house_id,
            ),
        )?;
        self.conn
            .execute(
                "INSERT INTO local_address_catalog(key,oblast_id,settlement_id,operator_id,provider_id,street_id,street_name,street_norm,house_id,house_name,house_norm,checked_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12) ON CONFLICT(key) DO UPDATE SET street_name=excluded.street_name,street_norm=excluded.street_norm,house_name=excluded.house_name,house_norm=excluded.house_norm,checked_at=excluded.checked_at",
                params![
                    key, oblast, settlement, verified.operator.id, verified.catalog
                    .provider_id, verified.catalog.street_id, input.street.trim(),
                    normalized.street, verified.catalog.house_id, input.house.trim(),
                    normalized.house, verified.binding.checked_at.to_rfc3339()
                ],
            )?;
        Ok(())
    }
    pub fn local_streets(
        &self,
        oblast: &str,
        settlement: &str,
        query: &str,
    ) -> Result<Vec<CatalogEntry>> {
        let query = query.trim().to_lowercase();
        Ok(
            self
                .conn
                .prepare(
                    "WITH streets AS (
                SELECT street_id, street_name, street_norm,
                       row_number() OVER identity_by_date AS rank,
                       max(instr(street_norm, ?3)) OVER identity AS matched
                FROM local_address_catalog
                WHERE oblast_id=?1 AND settlement_id=?2
                WINDOW identity AS (PARTITION BY operator_id, provider_id, street_id),
                       identity_by_date AS (identity ORDER BY julianday(checked_at) DESC, key)
             )
             SELECT street_id, street_name FROM streets
             WHERE rank=1 AND matched>0 ORDER BY street_norm, street_id LIMIT 100",
                )?
                .query_map(
                    params![oblast, settlement, query],
                    |row| {
                        Ok(CatalogEntry {
                            id: row.get(0)?,
                            name: row.get(1)?,
                        })
                    },
                )?
                .collect::<std::result::Result<_, _>>()?,
        )
    }
    pub fn local_houses(
        &self,
        settlement: &str,
        street: &str,
        query: &str,
    ) -> Result<Vec<CatalogEntry>> {
        let query = query.trim().to_lowercase();
        Ok(
            self
                .conn
                .prepare(
                    "SELECT house_id,house_name FROM local_address_catalog WHERE settlement_id=?1 AND street_id=?2 AND instr(house_norm,?3)>0 GROUP BY house_id,house_name ORDER BY house_norm LIMIT 250",
                )?
                .query_map(
                    params![settlement, street, query],
                    |row| Ok(CatalogEntry {
                        id: row.get(0)?,
                        name: row.get(1)?,
                    }),
                )?
                .collect::<std::result::Result<_, _>>()?,
        )
    }
    pub fn local_houses_by_name(
        &self,
        settlement: &str,
        street: &str,
        query: &str,
    ) -> Result<Vec<CatalogEntry>> {
        Ok(
            self
                .conn
                .prepare(
                    "SELECT house_id,house_name FROM local_address_catalog WHERE settlement_id=?1 AND street_norm=?2 AND instr(house_norm,?3)>0 GROUP BY house_id,house_name ORDER BY house_norm LIMIT 250",
                )?
                .query_map(
                    params![
                        settlement, street.trim().to_lowercase(), query.trim()
                        .to_lowercase()
                    ],
                    |row| Ok(CatalogEntry {
                        id: row.get(0)?,
                        name: row.get(1)?,
                    }),
                )?
                .collect::<std::result::Result<_, _>>()?,
        )
    }
}
