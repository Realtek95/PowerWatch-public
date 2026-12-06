//! Minimal Windows package adapters; domain scheduling is shared with desktop.
use windows::{
    ApplicationModel::{Package, StartupTask, StartupTaskState},
    Data::Xml::Dom::XmlDocument, Storage::ApplicationData,
    UI::Notifications::{ToastNotification, ToastNotificationManager, ToastNotifier},
    core::HSTRING,
};
pub fn data_directory() -> windows::core::Result<std::path::PathBuf> {
    Ok(ApplicationData::Current()?.LocalFolder()?.Path()?.to_string().into())
}
pub fn cache_directory() -> windows::core::Result<std::path::PathBuf> {
    Ok(ApplicationData::Current()?.LocalCacheFolder()?.Path()?.to_string().into())
}
pub fn setup_window(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == "main")
        .ok_or("missing main window")?;
    tauri::WebviewWindowBuilder::from_config(app, config)?
        .data_directory(cache_directory()?.join("WebView2"))
        .build()?;
    Ok(())
}
pub fn autostart_enabled() -> windows::core::Result<bool> {
    Ok(
        StartupTask::GetAsync(&HSTRING::from("PowerWatchStartup"))?.join()?.State()?
            == StartupTaskState::Enabled,
    )
}
pub fn set_autostart(enabled: bool) -> windows::core::Result<()> {
    let task = StartupTask::GetAsync(&HSTRING::from("PowerWatchStartup"))?.join()?;
    if enabled {
        if task.RequestEnableAsync()?.join()? != StartupTaskState::Enabled {
            return Err(
                windows::core::Error::from_hresult(
                    windows::core::HRESULT(0x80070005_u32 as i32),
                ),
            );
        }
    } else {
        task.Disable()?;
    }
    Ok(())
}
pub fn notifications_allowed() -> windows::core::Result<bool> {
    Ok(
        notifier()?.Setting()?
            == windows::UI::Notifications::NotificationSetting::Enabled,
    )
}
fn notifier() -> windows::core::Result<ToastNotifier> {
    let family = Package::Current()?.Id()?.FamilyName()?;
    ToastNotificationManager::CreateToastNotifierWithId(
        &HSTRING::from(format!("{family}!PowerWatch")),
    )
}
fn escaped(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
pub fn notify(title: &str, body: &str, sound: bool) -> windows::core::Result<()> {
    let xml = XmlDocument::new()?;
    xml.LoadXml(
        &HSTRING::from(
            format!(
                "<toast activationType=\"protocol\" launch=\"powerwatch-store://home\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual>{}</toast>",
                escaped(title), escaped(body), if sound { "" } else {
                "<audio silent=\"true\"/>" }
            ),
        ),
    )?;
    notifier()?.Show(&ToastNotification::CreateToastNotification(&xml)?)
}
