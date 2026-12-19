use rusqlite::Connection;

use crate::core::AppResult;

pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

pub const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "001_initial_schema",
    sql: r#"
CREATE TABLE IF NOT EXISTS devices (
    id TEXT PRIMARY KEY NOT NULL,
    serial TEXT NOT NULL UNIQUE,
    name TEXT,
    model TEXT,
    manufacturer TEXT,
    android_version TEXT,
    sdk_version INTEGER,
    connection_type TEXT NOT NULL CHECK (connection_type IN ('usb', 'wireless')),
    ip_address TEXT,
    port INTEGER,
    last_seen_at TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS device_profiles (
    id TEXT PRIMARY KEY NOT NULL,
    device_id TEXT NOT NULL,
    profile_name TEXT NOT NULL,
    max_size INTEGER NOT NULL DEFAULT 1920,
    video_bit_rate INTEGER NOT NULL DEFAULT 8000000,
    max_fps INTEGER NOT NULL DEFAULT 60,
    video_codec TEXT NOT NULL DEFAULT 'h264',
    audio_enabled INTEGER NOT NULL DEFAULT 1,
    stay_awake INTEGER NOT NULL DEFAULT 1,
    turn_screen_off INTEGER NOT NULL DEFAULT 0,
    is_default INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (device_id) REFERENCES devices(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY NOT NULL,
    device_id TEXT NOT NULL,
    profile_id TEXT,
    connection_type TEXT NOT NULL CHECK (connection_type IN ('usb', 'wireless')),
    status TEXT NOT NULL CHECK (status IN ('initializing', 'active', 'ended', 'failed')),
    started_at TEXT NOT NULL,
    ended_at TEXT,
    error_message TEXT,
    FOREIGN KEY (device_id) REFERENCES devices(id) ON DELETE CASCADE,
    FOREIGN KEY (profile_id) REFERENCES device_profiles(id) ON DELETE SET NULL
);

CREATE TABLE IF NOT EXISTS recordings (
    id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT,
    device_id TEXT NOT NULL,
    media_type TEXT NOT NULL CHECK (media_type IN ('recording', 'screenshot')),
    file_path TEXT NOT NULL,
    file_size_bytes INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER,
    width INTEGER,
    height INTEGER,
    created_at TEXT NOT NULL,
    FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE SET NULL,
    FOREIGN KEY (device_id) REFERENCES devices(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS transfers (
    id TEXT PRIMARY KEY NOT NULL,
    device_id TEXT NOT NULL,
    direction TEXT NOT NULL CHECK (direction IN ('push', 'pull')),
    local_path TEXT NOT NULL,
    remote_path TEXT NOT NULL,
    file_size_bytes INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL CHECK (status IN ('pending', 'in_progress', 'completed', 'failed', 'cancelled')),
    error_message TEXT,
    started_at TEXT NOT NULL,
    completed_at TEXT,
    FOREIGN KEY (device_id) REFERENCES devices(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS favorites (
    id TEXT PRIMARY KEY NOT NULL,
    device_id TEXT NOT NULL UNIQUE,
    display_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    FOREIGN KEY (device_id) REFERENCES devices(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS app_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    level TEXT NOT NULL CHECK (level IN ('trace', 'debug', 'info', 'warn', 'error')),
    module TEXT NOT NULL,
    message TEXT NOT NULL,
    context_json TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_devices_serial ON devices(serial);
CREATE INDEX IF NOT EXISTS idx_device_profiles_device_id ON device_profiles(device_id);
CREATE INDEX IF NOT EXISTS idx_sessions_device_id_started ON sessions(device_id, started_at DESC);
CREATE INDEX IF NOT EXISTS idx_recordings_device_id_created ON recordings(device_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_transfers_device_id_started ON transfers(device_id, started_at DESC);
CREATE INDEX IF NOT EXISTS idx_favorites_order ON favorites(display_order ASC);
CREATE INDEX IF NOT EXISTS idx_app_logs_created_level ON app_logs(created_at DESC, level);
"#,
}];

pub fn run_migrations(conn: &Connection) -> AppResult<usize> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL
        );",
    )?;

    let mut applied_count = 0usize;
    for migration in MIGRATIONS {
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
            [migration.version],
            |row| row.get(0),
        )?;

        if !exists {
            conn.execute_batch(migration.sql)?;
            conn.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![
                    migration.version,
                    migration.name,
                    crate::utils::now_utc_rfc3339()
                ],
            )?;
            applied_count += 1;
        }
    }

    Ok(applied_count)
}
