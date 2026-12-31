//! Geographic records and operator records deliberately use different IDs.
use crate::{AppState, CommandError};
use powerwatch_addresses::{Catalog, CatalogError, CatalogManifest};
use serde::{Deserialize, Serialize};
use std::path::Path;
include!(concat!(env!("OUT_DIR"), "/catalog_packages.rs"));
/// Bundled immutable hashes identify live catalogs; old versions are disposable
/// and can be reinstalled from bundled packages. Address records live elsewhere.
pub fn prune_catalogs(directory: &Path) -> std::io::Result<()> {
    let current: std::collections::HashSet<String> = PACKAGES
        .iter()
        .map(|(_, _, json)| {
            serde_json::from_str::<CatalogManifest>(json)
                .map(|manifest| format!("addresses-{}.sqlite3", manifest.sha256))
                .map_err(std::io::Error::other)
        })
        .collect::<std::io::Result<_>>()?;
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(rest) = name.strip_prefix("addresses-") else {
            continue;
        };
        let hash = rest.split(['.', '-']).next().unwrap_or_default();
        if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            continue;
        }
        let obsolete = rest == format!("{hash}.sqlite3") && !current.contains(name);
        let interrupted = name.ends_with(".part")
            && entry.metadata()?.modified()?.elapsed().unwrap_or_default()
                >= std::time::Duration::from_secs(86400);
        if obsolete || interrupted {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(())
}
impl From<CatalogError> for CommandError {
    fn from(error: CatalogError) -> Self {
        Self {
            code: if matches!(error, CatalogError::InvalidSelection) {
                "invalid_selection"
            } else {
                "catalog_unavailable"
            },
        }
    }
}
pub fn open(directory: &Path, oblast: &str) -> Result<Catalog, CommandError> {
    static INSTALL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = INSTALL
        .lock()
        .map_err(|_| CommandError {
            code: "catalog_unavailable",
        })?;
    let (_, bytes, json) = PACKAGES
        .iter()
        .find(|(id, _, _)| *id == oblast)
        .ok_or(CommandError {
            code: "invalid_selection",
        })?;
    let manifest: CatalogManifest = serde_json::from_str(json)
        .map_err(|_| CommandError {
            code: "catalog_unavailable",
        })?;
    let path = powerwatch_addresses::install(directory, *bytes, &manifest)?;
    Ok(Catalog::open(&path, &manifest.sha256)?)
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogKind {
    District,
    Community,
    Settlement,
    Street,
    House,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountryQuery {
    pub oblast_id: String,
    pub district_id: Option<String>,
    pub community_id: Option<String>,
    pub settlement_id: Option<String>,
    pub street_id: Option<String>,
    pub query: String,
    pub kind: CatalogKind,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CountryResult {
    version: String,
    items: Vec<CountryEntry>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CountryEntry {
    id: String,
    name: String,
    number: Option<String>,
    building: Option<String>,
    postcode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_street_id: Option<String>,
}
impl From<powerwatch_core::model::CatalogEntry> for CountryEntry {
    fn from(e: powerwatch_core::model::CatalogEntry) -> Self {
        Self {
            id: e.id,
            name: e.name,
            number: None,
            building: None,
            postcode: None,
            source_street_id: None,
        }
    }
}
#[tauri::command]
pub async fn get_country_catalog(
    request: CountryQuery,
    state: tauri::State<'_, AppState>,
) -> Result<CountryResult, CommandError> {
    let directory = state.catalog_directory.clone();
    let store_path = state.repo()?.store.path();
    tauri::async_runtime::spawn_blocking(move || {
            let catalog = open(&directory, &request.oblast_id)?;
            let mut items: Vec<CountryEntry> = match request.kind {
                CatalogKind::District => {
                    catalog
                        .districts(&request.oblast_id)?
                        .into_iter()
                        .map(Into::into)
                        .collect()
                }
                CatalogKind::Community => {
                    catalog
                        .communities(&request.oblast_id, request.district_id.as_deref())?
                        .into_iter()
                        .map(Into::into)
                        .collect()
                }
                CatalogKind::Settlement => {
                    catalog
                        .settlements(
                            &request.oblast_id,
                            request.district_id.as_deref(),
                            request.community_id.as_deref(),
                        )?
                        .into_iter()
                        .map(Into::into)
                        .collect()
                }
                CatalogKind::Street => {
                    catalog
                        .streets(
                            request
                                .settlement_id
                                .as_deref()
                                .ok_or(CommandError {
                                    code: "invalid_selection",
                                })?,
                            &request.query,
                        )?
                        .into_iter()
                        .map(Into::into)
                        .collect()
                }
                CatalogKind::House if request
                    .street_id
                    .as_deref()
                    .is_some_and(|id| id.starts_with("geo:")) => {
                    catalog
                        .houses(
                            request
                                .settlement_id
                                .as_deref()
                                .ok_or(CommandError {
                                    code: "invalid_selection",
                                })?,
                            request
                                .street_id
                                .as_deref()
                                .ok_or(CommandError {
                                    code: "invalid_selection",
                                })?,
                            &request.query,
                        )?
                        .into_iter()
                        .map(|e| CountryEntry {
                            id: e.id,
                            name: e.name,
                            number: Some(e.number),
                            building: Some(e.building),
                            postcode: e.postcode,
                            source_street_id: None,
                        })
                        .collect()
                }
                CatalogKind::House => Vec::new(),
            };
            if let (Some(path), Some(settlement)) = (
                store_path,
                request.settlement_id.as_deref(),
            ) {
                let store = powerwatch_storage::Store::open(path)?;
                let local = match request.kind {
                    CatalogKind::Street => {
                        store
                            .local_streets(
                                &request.oblast_id,
                                settlement,
                                &request.query,
                            )?
                    }
                    CatalogKind::House => {
                        let street = request
                            .street_id
                            .as_deref()
                            .ok_or(CommandError {
                                code: "invalid_selection",
                            })?;
                        if street.starts_with("geo:") {
                            match catalog.street_name(settlement, street)? {
                                Some(name) => {
                                    store
                                        .local_houses_by_name(settlement, &name, &request.query)?
                                }
                                None => Vec::new(),
                            }
                        } else {
                            store.local_houses(settlement, street, &request.query)?
                        }
                    }
                    _ => Vec::new(),
                };
                for entry in local {
                    if !items
                        .iter()
                        .any(|old| {
                            old.name.trim().to_lowercase()
                                == entry.name.trim().to_lowercase()
                        })
                    {
                        let mut converted: CountryEntry = entry.into();
                        if matches!(request.kind, CatalogKind::House)
                            && let Some(street) = request
                                .street_id
                                .as_deref()
                                .filter(|s| s.starts_with("geo:"))
                            && let Some(name) = catalog.street_name(settlement, street)?
                        {
                            converted.source_street_id = store
                                .local_house_street(settlement, &name, &converted.id)?;
                        }
                        items.push(converted);
                    }
                }
            }
            Ok(CountryResult {
                version: catalog.version().into(),
                items,
            })
        })
        .await
        .map_err(|_| CommandError {
            code: "internal_error",
        })?
}
