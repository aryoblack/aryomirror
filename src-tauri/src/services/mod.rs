use serde::{Deserialize, Serialize};

pub mod updater;

use std::path::Path;

use crate::adb::{
    capture_device_screenshot, connect_wireless_device, disconnect_wireless_device,
    discover_devices, enable_tcpip_mode, install_apk_file, list_remote_directory,
    pair_wireless_device, pull_remote_file, push_local_file, resolve_adb_binary,
    validate_adb_executable, AdbProbeResult, DiscoveredDevice, RemoteFileEntry,
    WirelessCommandResult,
};
use crate::core::{AppError, AppResult, AppState};
use crate::database::models::{
    AppLogEntry, DeviceProfileRecord, DeviceRecord, MediaRecord, SessionHistoryRecord,
    SettingEntry, TransferRecord,
};
use crate::database::repositories::{
    AppLogsRepository, DeviceProfilesRepository, DevicesRepository, FavoritesRepository,
    RecordingsRepository, SessionsRepository, SettingsRepository, TransfersRepository,
};
use crate::engine::scrcpy::control::{
    ControlMessage, ACTION_DOWN, ACTION_UP, AKEYCODE_APP_SWITCH, AKEYCODE_HOME, AKEYCODE_POWER,
    AKEYCODE_VOLUME_DOWN, AKEYCODE_VOLUME_UP, POINTER_ID_MOUSE, POWER_MODE_NORMAL, POWER_MODE_OFF,
};
use crate::engine::scrcpy::deploy::ScrcpyLaunchConfig;
use crate::engine::scrcpy::session::{
    start_scrcpy_session, ScrcpySessionInfo, ScrcpySessionStats,
};
use crate::engine::scrcpy::{engine_info, ScrcpyEngineInfo};
use crate::engine::stream::ws_server::start_loopback_ws_server;
use crate::security::{
    generate_session_token, resolve_safe_subpath, validate_device_serial,
    validate_remote_android_path, validate_setting_entry,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentStatus {
    pub app_name: String,
    pub app_version: String,
    pub os: String,
    pub arch: String,
    pub started_at: String,
    pub current_phase: String,
    pub db_path: String,
    pub migrations_applied: usize,
    pub active_streams: usize,
    pub adb: AdbProbeResult,
    pub scrcpy: ScrcpyEngineInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInventory {
    pub live_devices: Vec<DiscoveredDevice>,
    pub saved_devices: Vec<DeviceRecord>,
    pub favorite_device_ids: Vec<String>,
    pub scanned_at: String,
}

pub struct SystemService;

impl SystemService {
    pub fn get_environment_status(state: &AppState) -> AppResult<EnvironmentStatus> {
        let migrations_applied = state.db.applied_migrations_count()?;
        let configured_adb = configured_adb_path(state)?;
        let adb = resolve_adb_binary(configured_adb.as_deref());
        let scrcpy = engine_info();

        Ok(EnvironmentStatus {
            app_name: "AryoMirror".to_string(),
            app_version: state.app_version.clone(),
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            started_at: state.started_at.clone(),
            current_phase: "Production".to_string(),
            db_path: state.db_path.to_string_lossy().to_string(),
            migrations_applied,
            active_streams: state.stream_registry.active_count(),
            adb,
            scrcpy,
        })
    }

    pub fn get_recent_logs(state: &AppState, limit: usize) -> AppResult<Vec<AppLogEntry>> {
        state.db.with_conn(|conn| AppLogsRepository::recent(conn, limit))
    }
}

pub struct SettingsService;

impl SettingsService {
    pub fn get_all(state: &AppState) -> AppResult<Vec<SettingEntry>> {
        state.db.with_conn(SettingsRepository::get_all)
    }

    pub fn update(state: &AppState, key: &str, value: &str) -> AppResult<SettingEntry> {
        validate_setting_entry(key, value)?;
        state.db.with_conn(|conn| {
            let entry = SettingsRepository::upsert(conn, key, value)?;
            AppLogsRepository::insert(
                conn,
                "info",
                "services::settings",
                &format!("Updated setting '{}'", key),
                None,
            )?;
            Ok(entry)
        })
    }

    pub fn set_adb_path(state: &AppState, raw_path: Option<&str>) -> AppResult<AdbProbeResult> {
        let trimmed = raw_path.map(str::trim).unwrap_or("");
        if trimmed.is_empty() {
            state.db.with_conn(|conn| {
                SettingsRepository::upsert(conn, "adb_path", "")?;
                AppLogsRepository::insert(
                    conn,
                    "info",
                    "services::adb",
                    "Cleared custom ADB path; using auto-detection",
                    None,
                )
            })?;
            return Ok(resolve_adb_binary(None));
        }

        let probe = validate_adb_executable(trimmed)?;
        let resolved = probe.resolved_path.clone().unwrap_or_else(|| trimmed.to_string());
        state.db.with_conn(|conn| {
            SettingsRepository::upsert(conn, "adb_path", &resolved)?;
            AppLogsRepository::insert(
                conn,
                "info",
                "services::adb",
                &format!("Configured custom ADB path: {}", resolved),
                None,
            )
        })?;
        Ok(probe)
    }
}

pub struct DeviceService;

impl DeviceService {
    pub fn scan_devices(state: &AppState) -> AppResult<DeviceInventory> {
        let configured_adb = configured_adb_path(state)?;
        let live_devices = discover_devices(configured_adb.as_deref())?;

        let (saved_devices, favorite_device_ids) = state.db.with_conn(|conn| {
            for dev in &live_devices {
                DevicesRepository::upsert(
                    conn,
                    &dev.serial,
                    dev.market_name.as_deref(),
                    dev.model.as_deref(),
                    dev.manufacturer.as_deref(),
                    dev.android_version.as_deref(),
                    dev.sdk_version,
                    &dev.connection_type,
                    dev.ip_address.as_deref(),
                    dev.port.map(i64::from),
                )?;
            }

            let saved = DevicesRepository::list(conn)?;
            let favs = FavoritesRepository::list_device_ids(conn)?;
            Ok((saved, favs))
        })?;

        Ok(DeviceInventory {
            live_devices,
            saved_devices,
            favorite_device_ids,
            scanned_at: crate::utils::now_utc_rfc3339(),
        })
    }

    pub fn list_saved_devices(state: &AppState) -> AppResult<DeviceInventory> {
        let (saved_devices, favorite_device_ids) = state.db.with_conn(|conn| {
            let saved = DevicesRepository::list(conn)?;
            let favs = FavoritesRepository::list_device_ids(conn)?;
            Ok((saved, favs))
        })?;

        Ok(DeviceInventory {
            live_devices: Vec::new(),
            saved_devices,
            favorite_device_ids,
            scanned_at: crate::utils::now_utc_rfc3339(),
        })
    }

    pub fn toggle_favorite(state: &AppState, device_id: &str) -> AppResult<bool> {
        let trimmed = device_id.trim();
        if trimmed.is_empty() || trimmed.len() > 64 {
            return Err(AppError::Validation("Invalid device ID".to_string()));
        }
        state.db.with_conn(|conn| FavoritesRepository::toggle(conn, trimmed))
    }

    pub fn pair_wireless(
        state: &AppState,
        host: &str,
        port: u16,
        pairing_code: &str,
    ) -> AppResult<WirelessCommandResult> {
        let configured_adb = configured_adb_path(state)?;
        let res = pair_wireless_device(configured_adb.as_deref(), host, port, pairing_code)?;
        let _ = state.db.with_conn(|conn| {
            AppLogsRepository::insert(
                conn,
                "info",
                "services::wireless",
                &format!("Paired wireless ADB device {}", res.target),
                None,
            )
        });
        Ok(res)
    }

    pub fn connect_wireless(
        state: &AppState,
        host: &str,
        port: u16,
    ) -> AppResult<WirelessCommandResult> {
        let configured_adb = configured_adb_path(state)?;
        let res = connect_wireless_device(configured_adb.as_deref(), host, port)?;
        let _ = state.db.with_conn(|conn| {
            AppLogsRepository::insert(
                conn,
                "info",
                "services::wireless",
                &format!("Connected wireless ADB device {}", res.target),
                None,
            )
        });
        Ok(res)
    }

    pub fn disconnect_wireless(state: &AppState, serial: &str) -> AppResult<WirelessCommandResult> {
        let configured_adb = configured_adb_path(state)?;
        let res = disconnect_wireless_device(configured_adb.as_deref(), serial)?;
        let _ = state.db.with_conn(|conn| {
            AppLogsRepository::insert(
                conn,
                "info",
                "services::wireless",
                &format!("Disconnected wireless ADB device {}", res.target),
                None,
            )
        });
        Ok(res)
    }

    pub fn enable_tcpip(
        state: &AppState,
        serial: &str,
        port: u16,
    ) -> AppResult<WirelessCommandResult> {
        let configured_adb = configured_adb_path(state)?;
        let res = enable_tcpip_mode(configured_adb.as_deref(), serial, port)?;
        let _ = state.db.with_conn(|conn| {
            AppLogsRepository::insert(
                conn,
                "info",
                "services::wireless",
                &format!("Enabled TCP/IP mode on {}", res.target),
                None,
            )
        });
        Ok(res)
    }

    pub fn list_device_profiles(
        state: &AppState,
        device_id: &str,
    ) -> AppResult<Vec<DeviceProfileRecord>> {
        state
            .db
            .with_conn(|conn| DeviceProfilesRepository::list_for_device(conn, device_id))
    }

    pub fn save_device_profile(
        state: &AppState,
        id: Option<&str>,
        device_id: &str,
        profile_name: &str,
        max_size: i64,
        video_bit_rate: i64,
        max_fps: i64,
        video_codec: &str,
        is_default: bool,
    ) -> AppResult<DeviceProfileRecord> {
        if profile_name.trim().is_empty() || profile_name.len() > 64 {
            return Err(AppError::Validation(
                "Profile name must be 1 to 64 characters".to_string(),
            ));
        }
        state.db.with_conn(|conn| {
            DeviceProfilesRepository::upsert(
                conn,
                id,
                device_id,
                profile_name.trim(),
                max_size.clamp(480, 4096),
                video_bit_rate.clamp(500_000, 50_000_000),
                max_fps.clamp(15, 120),
                video_codec,
                is_default,
            )
        })
    }
}

fn configured_adb_path(state: &AppState) -> AppResult<Option<String>> {
    state.db.with_conn(|conn| {
        let entry = SettingsRepository::get(conn, "adb_path")?;
        Ok(entry.and_then(|s| {
            let t = s.value.trim().to_string();
            if t.is_empty() {
                None
            } else {
                Some(t)
            }
        }))
    })
}

pub struct MirrorService;

impl MirrorService {
    pub async fn start_session(
        state: &AppState,
        serial: &str,
        config: Option<ScrcpyLaunchConfig>,
    ) -> AppResult<ScrcpySessionInfo> {
        let valid_serial = validate_device_serial(serial)?.to_string();
        if let Some(existing) = state.stream_registry.find_by_serial(&valid_serial) {
            return Ok(existing);
        }
        let configured_adb = configured_adb_path(state)?;
        let probe = resolve_adb_binary(configured_adb.as_deref());
        let adb_path = probe.resolved_path.ok_or_else(|| {
            AppError::NotFound("ADB binary not found for scrcpy session".to_string())
        })?;

        let (mut active_session, video_rx, audio_rx) =
            start_scrcpy_session(&adb_path, &valid_serial, config.unwrap_or_default()).await?;

        let stream_token = generate_session_token();
        let ws_port = start_loopback_ws_server(
            video_rx,
            stream_token.clone(),
            active_session.cancel_token.clone(),
            true,
        )
        .await?;

        let audio_ws_port = if let Some(a_rx) = audio_rx {
            start_loopback_ws_server(
                a_rx,
                stream_token.clone(),
                active_session.cancel_token.clone(),
                false,
            )
            .await
            .unwrap_or(0)
        } else {
            0
        };

        active_session.info.ws_port = ws_port;
        active_session.info.audio_ws_port = audio_ws_port;
        active_session.info.stream_token = stream_token;

        let info = state.stream_registry.insert(active_session);

        let conn_type = if valid_serial.contains(':') {
            "wireless"
        } else {
            "usb"
        };

        let _ = state.db.with_conn(|conn| {
            let device = DevicesRepository::upsert(
                conn,
                &valid_serial,
                Some(&info.device_name),
                None,
                None,
                None,
                None,
                conn_type,
                None,
                None,
            )?;
            SessionsRepository::insert_active(conn, &info.session_id, &device.id, conn_type)?;
            AppLogsRepository::insert(
                conn,
                "info",
                "services::mirror",
                &format!(
                    "Started scrcpy v2.7 session {} on {} ({}x{})",
                    info.session_id, valid_serial, info.width, info.height
                ),
                None,
            )
        });

        Ok(info)
    }

    pub fn stop_session(state: &AppState, session_id: &str) -> AppResult<bool> {
        let stopped = state.stream_registry.stop(session_id);
        if stopped {
            let _ = state.db.with_conn(|conn| {
                SessionsRepository::mark_ended(conn, session_id, None)?;
                AppLogsRepository::insert(
                    conn,
                    "info",
                    "services::mirror",
                    &format!("Stopped scrcpy session {}", session_id),
                    None,
                )
            });
        }
        Ok(stopped)
    }

    pub fn session_stats(state: &AppState, session_id: &str) -> AppResult<ScrcpySessionStats> {
        state
            .stream_registry
            .stats(session_id)
            .ok_or_else(|| AppError::NotFound(format!("Session '{}' not active", session_id)))
    }

    pub fn list_active_sessions(state: &AppState) -> Vec<ScrcpySessionInfo> {
        state.stream_registry.list_active()
    }

    pub fn list_session_history(
        state: &AppState,
        limit: usize,
    ) -> AppResult<Vec<SessionHistoryRecord>> {
        state
            .db
            .with_conn(|conn| SessionsRepository::list_recent(conn, limit))
    }

    pub fn clear_session_history(state: &AppState) -> AppResult<usize> {
        state.db.with_conn(SessionsRepository::clear_ended)
    }

    pub fn send_touch(
        state: &AppState,
        session_id: &str,
        action: u8,
        x: i32,
        y: i32,
        screen_width: u16,
        screen_height: u16,
    ) -> AppResult<()> {
        if action > 2 {
            return Err(AppError::Validation("Invalid touch action".to_string()));
        }
        let pressure = if action == ACTION_UP { 0 } else { 0xFFFF };
        let buttons = if action == ACTION_UP { 0 } else { 1 };
        state.stream_registry.send_control(
            session_id,
            ControlMessage::InjectTouch {
                action,
                pointer_id: POINTER_ID_MOUSE,
                x,
                y,
                screen_width,
                screen_height,
                pressure,
                action_button: 1,
                buttons,
            },
        )
    }

    pub fn send_scroll(
        state: &AppState,
        session_id: &str,
        x: i32,
        y: i32,
        screen_width: u16,
        screen_height: u16,
        hscroll: i16,
        vscroll: i16,
    ) -> AppResult<()> {
        state.stream_registry.send_control(
            session_id,
            ControlMessage::InjectScroll {
                x,
                y,
                screen_width,
                screen_height,
                hscroll,
                vscroll,
                buttons: 0,
            },
        )
    }

    pub fn send_keycode(
        state: &AppState,
        session_id: &str,
        action: u8,
        keycode: u32,
        metastate: u32,
    ) -> AppResult<()> {
        if action > 1 {
            return Err(AppError::Validation("Invalid keycode action".to_string()));
        }
        state.stream_registry.send_control(
            session_id,
            ControlMessage::InjectKeycode {
                action,
                keycode,
                repeat: 0,
                metastate,
            },
        )
    }

    pub fn send_text(state: &AppState, session_id: &str, text: &str) -> AppResult<()> {
        if text.is_empty() || text.len() > 300 {
            return Err(AppError::Validation(
                "Text input must be 1 to 300 bytes".to_string(),
            ));
        }
        state.stream_registry.send_control(
            session_id,
            ControlMessage::InjectText {
                text: text.to_string(),
            },
        )
    }

    pub fn send_device_action(state: &AppState, session_id: &str, action: &str) -> AppResult<()> {
        match action {
            "back" => {
                state
                    .stream_registry
                    .send_control(session_id, ControlMessage::BackOrScreenOn { action: ACTION_DOWN })?;
                state
                    .stream_registry
                    .send_control(session_id, ControlMessage::BackOrScreenOn { action: ACTION_UP })
            }
            "home" => Self::tap_keycode(state, session_id, AKEYCODE_HOME),
            "recents" => Self::tap_keycode(state, session_id, AKEYCODE_APP_SWITCH),
            "power" => Self::tap_keycode(state, session_id, AKEYCODE_POWER),
            "volume_up" => Self::tap_keycode(state, session_id, AKEYCODE_VOLUME_UP),
            "volume_down" => Self::tap_keycode(state, session_id, AKEYCODE_VOLUME_DOWN),
            "rotate" => state
                .stream_registry
                .send_control(session_id, ControlMessage::RotateDevice),
            "screen_off" => state.stream_registry.send_control(
                session_id,
                ControlMessage::SetScreenPowerMode {
                    mode: POWER_MODE_OFF,
                },
            ),
            "screen_on" => state.stream_registry.send_control(
                session_id,
                ControlMessage::SetScreenPowerMode {
                    mode: POWER_MODE_NORMAL,
                },
            ),
            other => Err(AppError::Validation(format!(
                "Unsupported device action '{}'",
                other
            ))),
        }
    }

    fn tap_keycode(state: &AppState, session_id: &str, keycode: u32) -> AppResult<()> {
        Self::send_keycode(state, session_id, ACTION_DOWN, keycode, 0)?;
        Self::send_keycode(state, session_id, ACTION_UP, keycode, 0)
    }

    pub fn send_clipboard(
        state: &AppState,
        session_id: &str,
        text: &str,
        paste: bool,
    ) -> AppResult<()> {
        if text.is_empty() || text.len() > 65536 {
            return Err(AppError::Validation(
                "Clipboard text must be 1 to 65536 bytes".to_string(),
            ));
        }
        let seq = chrono::Utc::now().timestamp_millis().max(1) as u64;
        state.stream_registry.send_control(
            session_id,
            ControlMessage::SetClipboard {
                sequence: seq,
                paste,
                text: text.to_string(),
            },
        )
    }
}

pub struct MediaService;

impl MediaService {
    fn captures_dir(state: &AppState) -> std::path::PathBuf {
        state
            .db_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("captures")
    }

    fn resolve_output_path(
        custom_path_opt: Option<&str>,
        default_dir: &Path,
        default_rel: &str,
    ) -> AppResult<std::path::PathBuf> {
        match custom_path_opt.map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let candidate = std::path::PathBuf::from(raw);
                if !candidate.is_absolute()
                    || candidate
                        .components()
                        .any(|c| matches!(c, std::path::Component::ParentDir))
                {
                    return Err(AppError::Security(
                        "Destination path must be a valid absolute path without '..'".to_string(),
                    ));
                }
                Ok(candidate)
            }
            None => resolve_safe_subpath(default_dir, default_rel),
        }
    }

    pub fn capture_screenshot(
        state: &AppState,
        serial: &str,
        session_id: Option<&str>,
        output_path_opt: Option<&str>,
    ) -> AppResult<MediaRecord> {
        let valid_serial = validate_device_serial(serial)?.to_string();
        let configured_adb = configured_adb_path(state)?;
        let adb_path = resolve_adb_binary(configured_adb.as_deref())
            .resolved_path
            .ok_or_else(|| AppError::NotFound("ADB binary not found".to_string()))?;

        let ts = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        let file_name = format!("screenshots/screenshot_{}.png", ts);
        let out_path =
            Self::resolve_output_path(output_path_opt, &Self::captures_dir(state), &file_name)?;
        let size_bytes = capture_device_screenshot(Some(&adb_path), &valid_serial, &out_path)?;

        let conn_type = if valid_serial.contains(':') { "wireless" } else { "usb" };
        let record = state.db.with_conn(|conn| {
            let device = DevicesRepository::upsert(
                conn,
                &valid_serial,
                None,
                None,
                None,
                None,
                None,
                conn_type,
                None,
                None,
            )?;
            let rec = RecordingsRepository::insert(
                conn,
                session_id,
                &device.id,
                "screenshot",
                &out_path.to_string_lossy(),
                size_bytes as i64,
                None,
                None,
                None,
            )?;
            AppLogsRepository::insert(
                conn,
                "info",
                "services::media",
                &format!("Captured screenshot for {} ({} bytes)", valid_serial, size_bytes),
                None,
            )?;
            Ok(rec)
        })?;

        Ok(record)
    }

    pub fn start_recording(
        state: &AppState,
        session_id: &str,
        output_path_opt: Option<&str>,
    ) -> AppResult<String> {
        let ts = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        let rel = format!("recordings/recording_{}.mp4", ts);
        let out_path =
            Self::resolve_output_path(output_path_opt, &Self::captures_dir(state), &rel)?;
        state
            .stream_registry
            .start_recording(session_id, out_path.clone())?;
        Ok(out_path.to_string_lossy().to_string())
    }

    pub fn stop_recording(state: &AppState, session_id: &str) -> AppResult<MediaRecord> {
        let (serial, path, bytes_written, duration_ms, width, height) =
            state.stream_registry.stop_recording(session_id)?;

        let conn_type = if serial.contains(':') { "wireless" } else { "usb" };
        state.db.with_conn(|conn| {
            let device = DevicesRepository::upsert(
                conn,
                &serial,
                None,
                None,
                None,
                None,
                None,
                conn_type,
                None,
                None,
            )?;
            let rec = RecordingsRepository::insert(
                conn,
                Some(session_id),
                &device.id,
                "recording",
                &path.to_string_lossy(),
                bytes_written as i64,
                Some(duration_ms),
                Some(i64::from(width)),
                Some(i64::from(height)),
            )?;
            AppLogsRepository::insert(
                conn,
                "info",
                "services::media",
                &format!(
                    "Saved recording for {} ({} bytes, {} ms)",
                    serial, bytes_written, duration_ms
                ),
                None,
            )?;
            Ok(rec)
        })
    }

    pub fn list_recordings(state: &AppState, limit: usize) -> AppResult<Vec<MediaRecord>> {
        state
            .db
            .with_conn(|conn| RecordingsRepository::list(conn, limit))
    }

    pub fn delete_recording(state: &AppState, id: &str) -> AppResult<bool> {
        let path_opt = state
            .db
            .with_conn(|conn| RecordingsRepository::delete_by_id(conn, id))?;
        if let Some(p) = path_opt {
            let path = Path::new(&p);
            if path.is_file() {
                let _ = std::fs::remove_file(path);
            }
            return Ok(true);
        }
        Ok(false)
    }
}

pub struct FileTransferService;

impl FileTransferService {
    fn downloads_dir(state: &AppState) -> std::path::PathBuf {
        state
            .db_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("downloads")
    }

    pub fn list_remote(
        state: &AppState,
        serial: &str,
        remote_path: &str,
    ) -> AppResult<Vec<RemoteFileEntry>> {
        let configured_adb = configured_adb_path(state)?;
        list_remote_directory(configured_adb.as_deref(), serial, remote_path)
    }

    pub fn push_file(
        state: &AppState,
        serial: &str,
        local_path_str: &str,
        remote_dir: &str,
    ) -> AppResult<TransferRecord> {
        let valid_serial = validate_device_serial(serial)?.to_string();
        let valid_dir = validate_remote_android_path(remote_dir)?;
        let local_path = Path::new(local_path_str.trim());
        let file_name = local_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| AppError::Validation("Invalid local file path".to_string()))?;

        let remote_dest = if valid_dir.ends_with('/') {
            format!("{}{}", valid_dir, file_name)
        } else {
            format!("{}/{}", valid_dir, file_name)
        };

        let configured_adb = configured_adb_path(state)?;
        let size_bytes =
            push_local_file(configured_adb.as_deref(), &valid_serial, local_path, &remote_dest)?;

        let conn_type = if valid_serial.contains(':') { "wireless" } else { "usb" };
        state.db.with_conn(|conn| {
            let device = DevicesRepository::upsert(
                conn,
                &valid_serial,
                None,
                None,
                None,
                None,
                None,
                conn_type,
                None,
                None,
            )?;
            TransfersRepository::insert_completed(
                conn,
                &device.id,
                "push",
                &local_path.to_string_lossy(),
                &remote_dest,
                size_bytes as i64,
                "completed",
                None,
            )
        })
    }

    pub fn pull_file(
        state: &AppState,
        serial: &str,
        remote_path: &str,
        local_path_opt: Option<&str>,
    ) -> AppResult<TransferRecord> {
        let valid_serial = validate_device_serial(serial)?.to_string();
        let valid_remote = validate_remote_android_path(remote_path)?;
        let file_name = valid_remote
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::Validation("Invalid remote file path".to_string()))?;

        let local_dest =
            MediaService::resolve_output_path(local_path_opt, &Self::downloads_dir(state), file_name)?;

        let configured_adb = configured_adb_path(state)?;
        let size_bytes =
            pull_remote_file(configured_adb.as_deref(), &valid_serial, valid_remote, &local_dest)?;

        let conn_type = if valid_serial.contains(':') { "wireless" } else { "usb" };
        state.db.with_conn(|conn| {
            let device = DevicesRepository::upsert(
                conn,
                &valid_serial,
                None,
                None,
                None,
                None,
                None,
                conn_type,
                None,
                None,
            )?;
            TransfersRepository::insert_completed(
                conn,
                &device.id,
                "pull",
                &local_dest.to_string_lossy(),
                valid_remote,
                size_bytes as i64,
                "completed",
                None,
            )
        })
    }

    pub fn list_transfers(state: &AppState, limit: usize) -> AppResult<Vec<TransferRecord>> {
        state
            .db
            .with_conn(|conn| TransfersRepository::list(conn, limit))
    }

    pub fn install_apk(state: &AppState, serial: &str, local_path_str: &str) -> AppResult<String> {
        let valid_serial = validate_device_serial(serial)?.to_string();
        let configured_adb = configured_adb_path(state)?;
        let res = install_apk_file(
            configured_adb.as_deref(),
            &valid_serial,
            Path::new(local_path_str.trim()),
        )?;
        let _ = state.db.with_conn(|conn| {
            AppLogsRepository::insert(
                conn,
                "info",
                "services::apk",
                &format!("Installed APK on {}: {}", valid_serial, local_path_str.trim()),
                None,
            )
        });
        Ok(res)
    }
}
