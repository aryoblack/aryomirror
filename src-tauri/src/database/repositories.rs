use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::core::AppResult;
use crate::database::models::{
    AppLogEntry, DeviceProfileRecord, DeviceRecord, MediaRecord, SessionHistoryRecord,
    SettingEntry, TransferRecord,
};

pub struct SettingsRepository;

impl SettingsRepository {
    pub fn get_all(conn: &Connection) -> AppResult<Vec<SettingEntry>> {
        let mut stmt =
            conn.prepare("SELECT key, value, updated_at FROM settings ORDER BY key ASC")?;
        let rows = stmt.query_map([], |row| {
            Ok(SettingEntry {
                key: row.get(0)?,
                value: row.get(1)?,
                updated_at: row.get(2)?,
            })
        })?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn get(conn: &Connection, key: &str) -> AppResult<Option<SettingEntry>> {
        let row = conn
            .query_row(
                "SELECT key, value, updated_at FROM settings WHERE key = ?1",
                [key],
                |r| {
                    Ok(SettingEntry {
                        key: r.get(0)?,
                        value: r.get(1)?,
                        updated_at: r.get(2)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn upsert(conn: &Connection, key: &str, value: &str) -> AppResult<SettingEntry> {
        let now = crate::utils::now_utc_rfc3339();
        conn.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, now],
        )?;
        Ok(SettingEntry {
            key: key.to_string(),
            value: value.to_string(),
            updated_at: now,
        })
    }
}

pub struct AppLogsRepository;

impl AppLogsRepository {
    pub fn insert(
        conn: &Connection,
        level: &str,
        module: &str,
        message: &str,
        context_json: Option<&str>,
    ) -> AppResult<()> {
        conn.execute(
            "INSERT INTO app_logs (level, module, message, context_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                level,
                module,
                message,
                context_json,
                crate::utils::now_utc_rfc3339()
            ],
        )?;
        Ok(())
    }

    pub fn recent(conn: &Connection, limit: usize) -> AppResult<Vec<AppLogEntry>> {
        let capped = limit.min(200) as i64;
        let mut stmt = conn.prepare(
            "SELECT id, level, module, message, context_json, created_at
             FROM app_logs
             ORDER BY id DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([capped], |row| {
            Ok(AppLogEntry {
                id: row.get(0)?,
                level: row.get(1)?,
                module: row.get(2)?,
                message: row.get(3)?,
                context_json: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }
}

pub struct DevicesRepository;

impl DevicesRepository {
    pub fn list(conn: &Connection) -> AppResult<Vec<DeviceRecord>> {
        let mut stmt = conn.prepare(
            "SELECT id, serial, name, model, manufacturer, android_version, sdk_version,
                    connection_type, ip_address, port, last_seen_at, created_at, updated_at
             FROM devices
             ORDER BY last_seen_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(DeviceRecord {
                id: row.get(0)?,
                serial: row.get(1)?,
                name: row.get(2)?,
                model: row.get(3)?,
                manufacturer: row.get(4)?,
                android_version: row.get(5)?,
                sdk_version: row.get(6)?,
                connection_type: row.get(7)?,
                ip_address: row.get(8)?,
                port: row.get(9)?,
                last_seen_at: row.get(10)?,
                created_at: row.get(11)?,
                updated_at: row.get(12)?,
            })
        })?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn upsert(
        conn: &Connection,
        serial: &str,
        name: Option<&str>,
        model: Option<&str>,
        manufacturer: Option<&str>,
        android_version: Option<&str>,
        sdk_version: Option<i64>,
        connection_type: &str,
        ip_address: Option<&str>,
        port: Option<i64>,
    ) -> AppResult<DeviceRecord> {
        let now = crate::utils::now_utc_rfc3339();
        let existing_id: Option<String> = conn
            .query_row(
                "SELECT id FROM devices WHERE serial = ?1",
                [serial],
                |r| r.get(0),
            )
            .optional()?;

        let id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());

        conn.execute(
            "INSERT INTO devices (
                id, serial, name, model, manufacturer, android_version, sdk_version,
                connection_type, ip_address, port, last_seen_at, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, ?11)
            ON CONFLICT(serial) DO UPDATE SET
                name = COALESCE(excluded.name, devices.name),
                model = COALESCE(excluded.model, devices.model),
                manufacturer = COALESCE(excluded.manufacturer, devices.manufacturer),
                android_version = COALESCE(excluded.android_version, devices.android_version),
                sdk_version = COALESCE(excluded.sdk_version, devices.sdk_version),
                connection_type = excluded.connection_type,
                ip_address = COALESCE(excluded.ip_address, devices.ip_address),
                port = COALESCE(excluded.port, devices.port),
                last_seen_at = excluded.last_seen_at,
                updated_at = excluded.updated_at",
            params![
                id,
                serial,
                name,
                model,
                manufacturer,
                android_version,
                sdk_version,
                connection_type,
                ip_address,
                port,
                now
            ],
        )?;

        let record = conn.query_row(
            "SELECT id, serial, name, model, manufacturer, android_version, sdk_version,
                    connection_type, ip_address, port, last_seen_at, created_at, updated_at
             FROM devices WHERE serial = ?1",
            [serial],
            |row| {
                Ok(DeviceRecord {
                    id: row.get(0)?,
                    serial: row.get(1)?,
                    name: row.get(2)?,
                    model: row.get(3)?,
                    manufacturer: row.get(4)?,
                    android_version: row.get(5)?,
                    sdk_version: row.get(6)?,
                    connection_type: row.get(7)?,
                    ip_address: row.get(8)?,
                    port: row.get(9)?,
                    last_seen_at: row.get(10)?,
                    created_at: row.get(11)?,
                    updated_at: row.get(12)?,
                })
            },
        )?;

        Ok(record)
    }
}

pub struct FavoritesRepository;

impl FavoritesRepository {
    pub fn list_device_ids(conn: &Connection) -> AppResult<Vec<String>> {
        let mut stmt =
            conn.prepare("SELECT device_id FROM favorites ORDER BY display_order ASC, created_at ASC")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        let mut ids = Vec::new();
        for r in rows {
            ids.push(r?);
        }
        Ok(ids)
    }

    pub fn toggle(conn: &Connection, device_id: &str) -> AppResult<bool> {
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM favorites WHERE device_id = ?1)",
            [device_id],
            |r| r.get(0),
        )?;

        if exists {
            conn.execute("DELETE FROM favorites WHERE device_id = ?1", [device_id])?;
            Ok(false)
        } else {
            let id = Uuid::new_v4().to_string();
            let now = crate::utils::now_utc_rfc3339();
            conn.execute(
                "INSERT INTO favorites (id, device_id, display_order, created_at)
                 VALUES (?1, ?2, 0, ?3)",
                params![id, device_id, now],
            )?;
            Ok(true)
        }
    }
}

pub struct SessionsRepository;

impl SessionsRepository {
    pub fn insert_active(
        conn: &Connection,
        session_id: &str,
        device_id: &str,
        connection_type: &str,
    ) -> AppResult<()> {
        let now = crate::utils::now_utc_rfc3339();
        conn.execute(
            "INSERT INTO sessions (id, device_id, profile_id, connection_type, status, started_at)
             VALUES (?1, ?2, NULL, ?3, 'active', ?4)",
            params![session_id, device_id, connection_type, now],
        )?;
        Ok(())
    }

    pub fn mark_ended(conn: &Connection, session_id: &str, error_msg: Option<&str>) -> AppResult<()> {
        let now = crate::utils::now_utc_rfc3339();
        let status = if error_msg.is_some() { "failed" } else { "ended" };
        conn.execute(
            "UPDATE sessions SET status = ?1, ended_at = ?2, error_message = ?3 WHERE id = ?4",
            params![status, now, error_msg, session_id],
        )?;
        Ok(())
    }

    pub fn list_recent(conn: &Connection, limit: usize) -> AppResult<Vec<SessionHistoryRecord>> {
        let mut stmt = conn.prepare(
            "SELECT s.id, s.device_id, COALESCE(d.name, d.model, d.serial), d.serial,
                    s.connection_type, s.status, s.started_at, s.ended_at, s.error_message
             FROM sessions s
             LEFT JOIN devices d ON d.id = s.device_id
             ORDER BY s.started_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit.min(200) as i64], |row| {
            Ok(SessionHistoryRecord {
                id: row.get(0)?,
                device_id: row.get(1)?,
                device_name: row.get(2)?,
                serial: row.get(3)?,
                connection_type: row.get(4)?,
                status: row.get(5)?,
                started_at: row.get(6)?,
                ended_at: row.get(7)?,
                error_message: row.get(8)?,
            })
        })?;
        let mut items = Vec::new();
        for r in rows {
            items.push(r?);
        }
        Ok(items)
    }

    pub fn mark_stale_active_ended(conn: &Connection) -> AppResult<usize> {
        let now = crate::utils::now_utc_rfc3339();
        let updated = conn.execute(
            "UPDATE sessions SET status = 'ended', ended_at = ?1 WHERE status = 'active'",
            [now],
        )?;
        Ok(updated)
    }

    pub fn clear_ended(conn: &Connection) -> AppResult<usize> {
        let deleted = conn.execute("DELETE FROM sessions WHERE status != 'active'", [])?;
        Ok(deleted)
    }
}

pub struct DeviceProfilesRepository;

impl DeviceProfilesRepository {
    pub fn list_for_device(conn: &Connection, device_id: &str) -> AppResult<Vec<DeviceProfileRecord>> {
        let mut stmt = conn.prepare(
            "SELECT id, device_id, profile_name, max_size, video_bit_rate, max_fps, video_codec,
                    audio_enabled, stay_awake, turn_screen_off, is_default, created_at, updated_at
             FROM device_profiles
             WHERE device_id = ?1
             ORDER BY is_default DESC, updated_at DESC",
        )?;
        let rows = stmt.query_map([device_id], |row| {
            Ok(DeviceProfileRecord {
                id: row.get(0)?,
                device_id: row.get(1)?,
                profile_name: row.get(2)?,
                max_size: row.get(3)?,
                video_bit_rate: row.get(4)?,
                max_fps: row.get(5)?,
                video_codec: row.get(6)?,
                audio_enabled: row.get::<_, i64>(7)? != 0,
                stay_awake: row.get::<_, i64>(8)? != 0,
                turn_screen_off: row.get::<_, i64>(9)? != 0,
                is_default: row.get::<_, i64>(10)? != 0,
                created_at: row.get(11)?,
                updated_at: row.get(12)?,
            })
        })?;
        let mut items = Vec::new();
        for r in rows {
            items.push(r?);
        }
        Ok(items)
    }

    pub fn upsert(
        conn: &Connection,
        id: Option<&str>,
        device_id: &str,
        profile_name: &str,
        max_size: i64,
        video_bit_rate: i64,
        max_fps: i64,
        video_codec: &str,
        is_default: bool,
    ) -> AppResult<DeviceProfileRecord> {
        let profile_id = id
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let now = crate::utils::now_utc_rfc3339();

        conn.execute(
            "INSERT INTO device_profiles (
                id, device_id, profile_name, max_size, video_bit_rate, max_fps, video_codec,
                audio_enabled, stay_awake, turn_screen_off, is_default, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 1, 0, ?8, ?9, ?9)
             ON CONFLICT(id) DO UPDATE SET
                profile_name = excluded.profile_name,
                max_size = excluded.max_size,
                video_bit_rate = excluded.video_bit_rate,
                max_fps = excluded.max_fps,
                video_codec = excluded.video_codec,
                is_default = excluded.is_default,
                updated_at = excluded.updated_at",
            params![
                profile_id,
                device_id,
                profile_name,
                max_size,
                video_bit_rate,
                max_fps,
                video_codec,
                i64::from(is_default),
                now
            ],
        )?;

        Ok(DeviceProfileRecord {
            id: profile_id,
            device_id: device_id.to_string(),
            profile_name: profile_name.to_string(),
            max_size,
            video_bit_rate,
            max_fps,
            video_codec: video_codec.to_string(),
            audio_enabled: false,
            stay_awake: true,
            turn_screen_off: false,
            is_default,
            created_at: now.clone(),
            updated_at: now,
        })
    }
}

pub struct RecordingsRepository;

impl RecordingsRepository {
    pub fn insert(
        conn: &Connection,
        session_id: Option<&str>,
        device_id: &str,
        media_type: &str,
        file_path: &str,
        file_size_bytes: i64,
        duration_ms: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
    ) -> AppResult<MediaRecord> {
        let id = Uuid::new_v4().to_string();
        let now = crate::utils::now_utc_rfc3339();
        conn.execute(
            "INSERT INTO recordings (
                id, session_id, device_id, media_type, file_path,
                file_size_bytes, duration_ms, width, height, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                session_id,
                device_id,
                media_type,
                file_path,
                file_size_bytes,
                duration_ms,
                width,
                height,
                now
            ],
        )?;

        Ok(MediaRecord {
            id,
            session_id: session_id.map(str::to_string),
            device_id: device_id.to_string(),
            media_type: media_type.to_string(),
            file_path: file_path.to_string(),
            file_size_bytes,
            duration_ms,
            width,
            height,
            created_at: now,
        })
    }

    pub fn list(conn: &Connection, limit: usize) -> AppResult<Vec<MediaRecord>> {
        let mut stmt = conn.prepare(
            "SELECT id, session_id, device_id, media_type, file_path,
                    file_size_bytes, duration_ms, width, height, created_at
             FROM recordings
             ORDER BY created_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit.min(200) as i64], |row| {
            Ok(MediaRecord {
                id: row.get(0)?,
                session_id: row.get(1)?,
                device_id: row.get(2)?,
                media_type: row.get(3)?,
                file_path: row.get(4)?,
                file_size_bytes: row.get(5)?,
                duration_ms: row.get(6)?,
                width: row.get(7)?,
                height: row.get(8)?,
                created_at: row.get(9)?,
            })
        })?;
        let mut items = Vec::new();
        for r in rows {
            items.push(r?);
        }
        Ok(items)
    }

    pub fn delete_by_id(conn: &Connection, id: &str) -> AppResult<Option<String>> {
        let path: Option<String> = conn
            .query_row("SELECT file_path FROM recordings WHERE id = ?1", [id], |r| r.get(0))
            .optional()?;
        if path.is_some() {
            conn.execute("DELETE FROM recordings WHERE id = ?1", [id])?;
        }
        Ok(path)
    }
}

pub struct TransfersRepository;

impl TransfersRepository {
    pub fn insert_completed(
        conn: &Connection,
        device_id: &str,
        direction: &str,
        local_path: &str,
        remote_path: &str,
        file_size_bytes: i64,
        status: &str,
        error_message: Option<&str>,
    ) -> AppResult<TransferRecord> {
        let id = Uuid::new_v4().to_string();
        let now = crate::utils::now_utc_rfc3339();
        conn.execute(
            "INSERT INTO transfers (
                id, device_id, direction, local_path, remote_path,
                file_size_bytes, status, error_message, started_at, completed_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
            params![
                id,
                device_id,
                direction,
                local_path,
                remote_path,
                file_size_bytes,
                status,
                error_message,
                now
            ],
        )?;

        Ok(TransferRecord {
            id,
            device_id: device_id.to_string(),
            direction: direction.to_string(),
            local_path: local_path.to_string(),
            remote_path: remote_path.to_string(),
            file_size_bytes,
            status: status.to_string(),
            error_message: error_message.map(str::to_string),
            started_at: now.clone(),
            completed_at: Some(now),
        })
    }

    pub fn list(conn: &Connection, limit: usize) -> AppResult<Vec<TransferRecord>> {
        let mut stmt = conn.prepare(
            "SELECT id, device_id, direction, local_path, remote_path,
                    file_size_bytes, status, error_message, started_at, completed_at
             FROM transfers
             ORDER BY started_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit.min(200) as i64], |row| {
            Ok(TransferRecord {
                id: row.get(0)?,
                device_id: row.get(1)?,
                direction: row.get(2)?,
                local_path: row.get(3)?,
                remote_path: row.get(4)?,
                file_size_bytes: row.get(5)?,
                status: row.get(6)?,
                error_message: row.get(7)?,
                started_at: row.get(8)?,
                completed_at: row.get(9)?,
            })
        })?;
        let mut items = Vec::new();
        for r in rows {
            items.push(r?);
        }
        Ok(items)
    }
}
