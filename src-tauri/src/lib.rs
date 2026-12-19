pub mod adb;
pub mod commands;
pub mod core;
pub mod database;
pub mod engine;
pub mod events;
pub mod security;
pub mod services;
pub mod utils;

use tauri::Manager;
use tracing::info;

use crate::core::AppState;
use crate::database::repositories::{AppLogsRepository, SessionsRepository};
use crate::database::Database;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    utils::init_tracing();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            let db_path = app_data_dir.join("aryomirror.db");
            let db = Database::open(&db_path)?;

            let _ = db.with_conn(|conn| {
                let _ = SessionsRepository::mark_stale_active_ended(conn);
                AppLogsRepository::insert(
                    conn,
                    "info",
                    "core::startup",
                    "AryoMirror backend initialized",
                    None,
                )
            });

            info!(db_path = %db_path.display(), "AryoMirror initialized");

            let version = app.package_info().version.to_string();
            let state = AppState::new(db, db_path, version);
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_environment_status,
            commands::get_settings,
            commands::update_setting,
            commands::set_adb_path,
            commands::get_recent_logs,
            commands::scan_devices,
            commands::list_saved_devices,
            commands::toggle_favorite_device,
            commands::pair_wireless_device,
            commands::connect_wireless_device,
            commands::disconnect_wireless_device,
            commands::enable_device_tcpip,
            commands::start_mirror_session,
            commands::stop_mirror_session,
            commands::get_mirror_session_stats,
            commands::send_touch_event,
            commands::send_scroll_event,
            commands::send_keycode_event,
            commands::send_text_input,
            commands::send_device_action,
            commands::send_clipboard_text,
            commands::capture_screenshot,
            commands::start_recording,
            commands::stop_recording,
            commands::list_recordings,
            commands::delete_recording,
            commands::list_remote_files,
            commands::push_file_to_device,
            commands::pull_file_from_device,
            commands::list_transfers,
            commands::list_active_sessions,
            commands::list_session_history,
            commands::clear_session_history,
            commands::list_device_profiles,
            commands::save_device_profile,
            commands::set_window_fullscreen,
            commands::set_window_always_on_top,
            commands::install_apk_on_device,
            commands::reveal_in_explorer,
            commands::check_for_updates,
            commands::download_and_install_update,
            commands::open_support_url,
        ])
        .build(tauri::generate_context!())
        .expect("error while building AryoMirror Tauri application")
        .run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                let state = app_handle.state::<AppState>();
                state.stream_registry.cancel_all();
                let _ = state.db.with_conn(SessionsRepository::mark_stale_active_ended);
            }
        });
}
