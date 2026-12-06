//! Store packages are serviced only by Microsoft Store, including direct IPC calls.
use crate::CommandError;
use powerwatch_updates::UpdateConfig;
use serde::Serialize;
pub fn managed_by_store() -> bool {
    true
}
pub fn config() -> Result<UpdateConfig, CommandError> {
    let mut value: UpdateConfig = serde_json::from_str(
            include_str!("../../../../assets/update-config.json"),
        )
        .map_err(|_| CommandError {
            code: "update_invalid",
        })?;
    value.published = false;
    Ok(value)
}
#[derive(Default)]
pub struct UpdateState {
    _private: (),
}
pub fn maintain_cache(_: &tauri::AppHandle) {}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateResult {
    status: &'static str,
    phase: &'static str,
    version: Option<String>,
    notes: Option<String>,
    size: Option<u64>,
}
fn disabled() -> UpdateResult {
    UpdateResult {
        status: "disabled",
        phase: "idle",
        version: None,
        notes: None,
        size: None,
    }
}
#[tauri::command]
pub async fn get_update_status() -> Result<UpdateResult, CommandError> {
    Ok(disabled())
}
#[tauri::command]
pub async fn check_updates(automatic: bool) -> Result<UpdateResult, CommandError> {
    let _ = automatic;
    Ok(disabled())
}
#[tauri::command]
pub async fn download_update() -> Result<UpdateResult, CommandError> {
    Err(CommandError {
        code: "update_unavailable",
    })
}
#[tauri::command]
pub async fn install_update() -> Result<&'static str, CommandError> {
    Err(CommandError {
        code: "update_unavailable",
    })
}
