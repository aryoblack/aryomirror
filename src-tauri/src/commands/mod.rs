use tauri::{AppHandle, Emitter, State, Window};

use crate::adb::{AdbProbeResult, RemoteFileEntry, WirelessCommandResult};
use crate::core::{AppResult, AppState};
use crate::database::models::{
    AppLogEntry, DeviceProfileRecord, MediaRecord, SessionHistoryRecord, SettingEntry,
    TransferRecord,
};
use crate::engine::scrcpy::deploy::ScrcpyLaunchConfig;
use crate::engine::scrcpy::session::{ScrcpySessionInfo, ScrcpySessionStats};
use crate::events::{DEVICE_LIST_CHANGED_EVENT, SESSION_STATE_CHANGED_EVENT};
use crate::services::updater::{
    check_github_updates, download_and_launch_installer, UpdateCheckResult,
};
use crate::services::{
    DeviceInventory, DeviceService, EnvironmentStatus, FileTransferService, MediaService,
    MirrorService, SettingsService, SystemService,
};

#[tauri::command]
pub fn get_environment_status(state: State<'_, AppState>) -> AppResult<EnvironmentStatus> {
    SystemService::get_environment_status(&state)
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppResult<Vec<SettingEntry>> {
    SettingsService::get_all(&state)
}

#[tauri::command]
pub fn update_setting(
    state: State<'_, AppState>,
    key: String,
    value: String,
) -> AppResult<SettingEntry> {
    SettingsService::update(&state, &key, &value)
}

#[tauri::command]
pub fn set_adb_path(
    state: State<'_, AppState>,
    adb_path: Option<String>,
) -> AppResult<AdbProbeResult> {
    SettingsService::set_adb_path(&state, adb_path.as_deref())
}

#[tauri::command]
pub fn get_recent_logs(state: State<'_, AppState>, limit: Option<usize>) -> AppResult<Vec<AppLogEntry>> {
    SystemService::get_recent_logs(&state, limit.unwrap_or(50))
}

#[tauri::command]
pub async fn scan_devices(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<DeviceInventory> {
    let inventory = DeviceService::scan_devices(&state)?;
    let _ = app.emit(DEVICE_LIST_CHANGED_EVENT, &inventory);
    Ok(inventory)
}

#[tauri::command]
pub fn list_saved_devices(state: State<'_, AppState>) -> AppResult<DeviceInventory> {
    DeviceService::list_saved_devices(&state)
}

#[tauri::command]
pub fn toggle_favorite_device(
    state: State<'_, AppState>,
    device_id: String,
) -> AppResult<bool> {
    DeviceService::toggle_favorite(&state, &device_id)
}

#[tauri::command]
pub async fn pair_wireless_device(
    state: State<'_, AppState>,
    host: String,
    port: u16,
    pairing_code: String,
) -> AppResult<WirelessCommandResult> {
    DeviceService::pair_wireless(&state, &host, port, &pairing_code)
}

#[tauri::command]
pub async fn connect_wireless_device(
    app: AppHandle,
    state: State<'_, AppState>,
    host: String,
    port: u16,
) -> AppResult<WirelessCommandResult> {
    let res = DeviceService::connect_wireless(&state, &host, port)?;
    if let Ok(inventory) = DeviceService::scan_devices(&state) {
        let _ = app.emit(DEVICE_LIST_CHANGED_EVENT, &inventory);
    }
    Ok(res)
}

#[tauri::command]
pub async fn disconnect_wireless_device(
    app: AppHandle,
    state: State<'_, AppState>,
    serial: String,
) -> AppResult<WirelessCommandResult> {
    let res = DeviceService::disconnect_wireless(&state, &serial)?;
    if let Ok(inventory) = DeviceService::scan_devices(&state) {
        let _ = app.emit(DEVICE_LIST_CHANGED_EVENT, &inventory);
    }
    Ok(res)
}

#[tauri::command]
pub async fn enable_device_tcpip(
    state: State<'_, AppState>,
    serial: String,
    port: Option<u16>,
) -> AppResult<WirelessCommandResult> {
    DeviceService::enable_tcpip(&state, &serial, port.unwrap_or(5555))
}

#[tauri::command]
pub async fn start_mirror_session(
    app: AppHandle,
    state: State<'_, AppState>,
    serial: String,
    config: Option<ScrcpyLaunchConfig>,
) -> AppResult<ScrcpySessionInfo> {
    let info = MirrorService::start_session(&state, &serial, config).await?;
    let _ = app.emit(SESSION_STATE_CHANGED_EVENT, &info);
    Ok(info)
}

#[tauri::command]
pub fn stop_mirror_session(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
) -> AppResult<bool> {
    let stopped = MirrorService::stop_session(&state, &session_id)?;
    let _ = app.emit(SESSION_STATE_CHANGED_EVENT, &session_id);
    Ok(stopped)
}

#[tauri::command]
pub fn get_mirror_session_stats(
    state: State<'_, AppState>,
    session_id: String,
) -> AppResult<ScrcpySessionStats> {
    MirrorService::session_stats(&state, &session_id)
}

#[tauri::command]
pub fn send_touch_event(
    state: State<'_, AppState>,
    session_id: String,
    action: u8,
    x: i32,
    y: i32,
    screen_width: u16,
    screen_height: u16,
) -> AppResult<()> {
    MirrorService::send_touch(&state, &session_id, action, x, y, screen_width, screen_height)
}

#[tauri::command]
pub fn send_scroll_event(
    state: State<'_, AppState>,
    session_id: String,
    x: i32,
    y: i32,
    screen_width: u16,
    screen_height: u16,
    hscroll: i16,
    vscroll: i16,
) -> AppResult<()> {
    MirrorService::send_scroll(
        &state,
        &session_id,
        x,
        y,
        screen_width,
        screen_height,
        hscroll,
        vscroll,
    )
}

#[tauri::command]
pub fn send_keycode_event(
    state: State<'_, AppState>,
    session_id: String,
    action: u8,
    keycode: u32,
    metastate: Option<u32>,
) -> AppResult<()> {
    MirrorService::send_keycode(&state, &session_id, action, keycode, metastate.unwrap_or(0))
}

#[tauri::command]
pub fn send_text_input(
    state: State<'_, AppState>,
    session_id: String,
    text: String,
) -> AppResult<()> {
    MirrorService::send_text(&state, &session_id, &text)
}

#[tauri::command]
pub fn send_device_action(
    state: State<'_, AppState>,
    session_id: String,
    action: String,
) -> AppResult<()> {
    MirrorService::send_device_action(&state, &session_id, &action)
}

#[tauri::command]
pub fn send_clipboard_text(
    state: State<'_, AppState>,
    session_id: String,
    text: String,
    paste: Option<bool>,
) -> AppResult<()> {
    MirrorService::send_clipboard(&state, &session_id, &text, paste.unwrap_or(false))
}

#[tauri::command]
pub async fn capture_screenshot(
    state: State<'_, AppState>,
    serial: String,
    session_id: Option<String>,
    output_path: Option<String>,
) -> AppResult<MediaRecord> {
    MediaService::capture_screenshot(&state, &serial, session_id.as_deref(), output_path.as_deref())
}

#[tauri::command]
pub fn start_recording(
    state: State<'_, AppState>,
    session_id: String,
    output_path: Option<String>,
) -> AppResult<String> {
    MediaService::start_recording(&state, &session_id, output_path.as_deref())
}

#[tauri::command]
pub fn stop_recording(state: State<'_, AppState>, session_id: String) -> AppResult<MediaRecord> {
    MediaService::stop_recording(&state, &session_id)
}

#[tauri::command]
pub fn list_recordings(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> AppResult<Vec<MediaRecord>> {
    MediaService::list_recordings(&state, limit.unwrap_or(50))
}

#[tauri::command]
pub fn delete_recording(state: State<'_, AppState>, id: String) -> AppResult<bool> {
    MediaService::delete_recording(&state, &id)
}

#[tauri::command]
pub async fn list_remote_files(
    state: State<'_, AppState>,
    serial: String,
    remote_path: String,
) -> AppResult<Vec<RemoteFileEntry>> {
    FileTransferService::list_remote(&state, &serial, &remote_path)
}

#[tauri::command]
pub async fn push_file_to_device(
    state: State<'_, AppState>,
    serial: String,
    local_path: String,
    remote_dir: String,
) -> AppResult<TransferRecord> {
    FileTransferService::push_file(&state, &serial, &local_path, &remote_dir)
}

#[tauri::command]
pub async fn pull_file_from_device(
    state: State<'_, AppState>,
    serial: String,
    remote_path: String,
    local_path: Option<String>,
) -> AppResult<TransferRecord> {
    FileTransferService::pull_file(&state, &serial, &remote_path, local_path.as_deref())
}

#[tauri::command]
pub fn list_transfers(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> AppResult<Vec<TransferRecord>> {
    FileTransferService::list_transfers(&state, limit.unwrap_or(50))
}

#[tauri::command]
pub fn list_active_sessions(state: State<'_, AppState>) -> Vec<ScrcpySessionInfo> {
    MirrorService::list_active_sessions(&state)
}

#[tauri::command]
pub fn list_session_history(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> AppResult<Vec<SessionHistoryRecord>> {
    MirrorService::list_session_history(&state, limit.unwrap_or(50))
}

#[tauri::command]
pub fn clear_session_history(state: State<'_, AppState>) -> AppResult<usize> {
    MirrorService::clear_session_history(&state)
}

#[tauri::command]
pub fn list_device_profiles(
    state: State<'_, AppState>,
    device_id: String,
) -> AppResult<Vec<DeviceProfileRecord>> {
    DeviceService::list_device_profiles(&state, &device_id)
}

#[tauri::command]
pub fn save_device_profile(
    state: State<'_, AppState>,
    id: Option<String>,
    device_id: String,
    profile_name: String,
    max_size: i64,
    video_bit_rate: i64,
    max_fps: i64,
    video_codec: String,
    is_default: bool,
) -> AppResult<DeviceProfileRecord> {
    DeviceService::save_device_profile(
        &state,
        id.as_deref(),
        &device_id,
        &profile_name,
        max_size,
        video_bit_rate,
        max_fps,
        &video_codec,
        is_default,
    )
}

#[tauri::command]
pub fn set_window_fullscreen(window: Window, fullscreen: bool) -> AppResult<()> {
    window
        .set_fullscreen(fullscreen)
        .map_err(|e| crate::core::AppError::Internal(format!("Failed to set fullscreen: {}", e)))
}

#[tauri::command]
pub fn set_window_always_on_top(window: Window, always_on_top: bool) -> AppResult<()> {
    window.set_always_on_top(always_on_top).map_err(|e| {
        crate::core::AppError::Internal(format!("Failed to set always-on-top: {}", e))
    })
}

#[tauri::command]
pub async fn install_apk_on_device(
    state: State<'_, AppState>,
    serial: String,
    local_path: String,
) -> AppResult<String> {
    FileTransferService::install_apk(&state, &serial, &local_path)
}

#[tauri::command]
pub fn reveal_in_explorer(file_path: String) -> AppResult<()> {
    let trimmed = file_path.trim();
    if trimmed.is_empty() {
        return Err(crate::core::AppError::Validation(
            "File path cannot be empty".to_string(),
        ));
    }

    let path = std::path::Path::new(trimmed);
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(crate::core::AppError::Security(
            "Path must be absolute without '..'".to_string(),
        ));
    }

    #[cfg(windows)]
    {
        if path.exists() {
            let canonical = std::fs::canonicalize(path)?;
            let clean = canonical
                .to_string_lossy()
                .trim_start_matches(r"\\?\")
                .to_string();
            std::process::Command::new("explorer.exe")
                .arg(format!("/select,{}", clean))
                .spawn()?;
            return Ok(());
        } else if let Some(parent) = path.parent().filter(|p| p.is_dir()) {
            let canonical = std::fs::canonicalize(parent)?;
            let clean = canonical
                .to_string_lossy()
                .trim_start_matches(r"\\?\")
                .to_string();
            std::process::Command::new("explorer.exe")
                .arg(clean)
                .spawn()?;
            return Ok(());
        }
    }

    Err(crate::core::AppError::NotFound(
        "File or parent folder no longer exists on disk".to_string(),
    ))
}

#[tauri::command]
pub async fn check_for_updates(
    state: State<'_, AppState>,
    repo: String,
) -> AppResult<UpdateCheckResult> {
    check_github_updates(&state, &repo).await
}

#[tauri::command]
pub async fn download_and_install_update(
    state: State<'_, AppState>,
    installer_url: String,
    installer_name: String,
) -> AppResult<String> {
    download_and_launch_installer(&state, &installer_url, &installer_name).await
}

#[tauri::command]
pub fn open_support_url() -> AppResult<()> {
    const SAWERIA_URL: &str = "https://saweria.co/aryocoding";
    #[cfg(windows)]
    {
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", SAWERIA_URL])
            .spawn()?;
    }
    Ok(())
}
