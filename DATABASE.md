# AryoMirror Database Design

## 1. Overview

AryoMirror uses **SQLite** (via `rusqlite` with `bundled` SQLite in Rust) stored in the user's Tauri application data directory (`%APPDATA%\com.aryomirror.app\aryomirror.db` or equivalent OS app-data path).

- **Journal Mode**: `WAL` (Write-Ahead Logging) for concurrent read/write performance.
- **Foreign Keys**: `PRAGMA foreign_keys = ON;` enforced on every connection.
- **Migrations**: Versioned, idempotent SQL migrations tracked in a `schema_migrations` table and executed automatically on startup.
- **Pattern**: Repository pattern under `src-tauri/src/database/repositories/`.

## 2. Schema & Tables

### `devices`
Stores known physical and wireless Android devices.
- `id` (TEXT PK, UUID or canonical device identifier)
- `serial` (TEXT UNIQUE NOT NULL)
- `name` (TEXT)
- `model` (TEXT)
- `manufacturer` (TEXT)
- `android_version` (TEXT)
- `sdk_version` (INTEGER)
- `connection_type` (TEXT NOT NULL: `'usb' | 'wireless'`)
- `ip_address` (TEXT)
- `port` (INTEGER)
- `last_seen_at` (TEXT NOT NULL, ISO-8601 UTC)
- `created_at` (TEXT NOT NULL)
- `updated_at` (TEXT NOT NULL)

### `device_profiles`
Per-device mirroring and control presets.
- `id` (TEXT PK)
- `device_id` (TEXT NOT NULL, FK -> `devices.id` ON DELETE CASCADE)
- `profile_name` (TEXT NOT NULL)
- `max_size` (INTEGER NOT NULL DEFAULT 1920)
- `video_bit_rate` (INTEGER NOT NULL DEFAULT 8000000)
- `max_fps` (INTEGER NOT NULL DEFAULT 60)
- `video_codec` (TEXT NOT NULL DEFAULT `'h264'`)
- `audio_enabled` (INTEGER NOT NULL DEFAULT 1)
- `stay_awake` (INTEGER NOT NULL DEFAULT 1)
- `turn_screen_off` (INTEGER NOT NULL DEFAULT 0)
- `is_default` (INTEGER NOT NULL DEFAULT 0)
- `created_at` (TEXT NOT NULL)
- `updated_at` (TEXT NOT NULL)

### `sessions`
Tracks mirroring sessions for history, diagnostics, and cleanup auditing.
- `id` (TEXT PK)
- `device_id` (TEXT NOT NULL, FK -> `devices.id` ON DELETE CASCADE)
- `profile_id` (TEXT, FK -> `device_profiles.id` ON DELETE SET NULL)
- `connection_type` (TEXT NOT NULL)
- `status` (TEXT NOT NULL: `'initializing' | 'active' | 'ended' | 'failed'`)
- `started_at` (TEXT NOT NULL)
- `ended_at` (TEXT)
- `error_message` (TEXT)

### `recordings`
Metadata for screen recordings and screenshots captured by AryoMirror.
- `id` (TEXT PK)
- `session_id` (TEXT, FK -> `sessions.id` ON DELETE SET NULL)
- `device_id` (TEXT NOT NULL, FK -> `devices.id` ON DELETE CASCADE)
- `media_type` (TEXT NOT NULL: `'recording' | 'screenshot'`)
- `file_path` (TEXT NOT NULL)
- `file_size_bytes` (INTEGER NOT NULL DEFAULT 0)
- `duration_ms` (INTEGER)
- `width` (INTEGER)
- `height` (INTEGER)
- `created_at` (TEXT NOT NULL)

### `transfers`
Audit log of bidirectional file transfers (`push` / `pull`).
- `id` (TEXT PK)
- `device_id` (TEXT NOT NULL, FK -> `devices.id` ON DELETE CASCADE)
- `direction` (TEXT NOT NULL: `'push' | 'pull'`)
- `local_path` (TEXT NOT NULL)
- `remote_path` (TEXT NOT NULL)
- `file_size_bytes` (INTEGER NOT NULL DEFAULT 0)
- `status` (TEXT NOT NULL: `'pending' | 'in_progress' | 'completed' | 'failed' | 'cancelled'`)
- `error_message` (TEXT)
- `started_at` (TEXT NOT NULL)
- `completed_at` (TEXT)

### `settings`
Key-value application settings store.
- `key` (TEXT PK)
- `value` (TEXT NOT NULL)
- `updated_at` (TEXT NOT NULL)

### `favorites`
Pinned devices for quick access on the Dashboard.
- `id` (TEXT PK)
- `device_id` (TEXT NOT NULL UNIQUE, FK -> `devices.id` ON DELETE CASCADE)
- `display_order` (INTEGER NOT NULL DEFAULT 0)
- `created_at` (TEXT NOT NULL)

### `app_logs`
Structured application/diagnostic events persisted for troubleshooting.
- `id` (INTEGER PK AUTOINCREMENT)
- `level` (TEXT NOT NULL: `'trace' | 'debug' | 'info' | 'warn' | 'error'`)
- `module` (TEXT NOT NULL)
- `message` (TEXT NOT NULL)
- `context_json` (TEXT)
- `created_at` (TEXT NOT NULL)

## 3. Indexes
- `idx_devices_serial` on `devices(serial)`
- `idx_device_profiles_device_id` on `device_profiles(device_id)`
- `idx_sessions_device_id_started` on `sessions(device_id, started_at DESC)`
- `idx_recordings_device_id_created` on `recordings(device_id, created_at DESC)`
- `idx_transfers_device_id_started` on `transfers(device_id, started_at DESC)`
- `idx_favorites_order` on `favorites(display_order ASC)`
- `idx_app_logs_created_level` on `app_logs(created_at DESC, level)`
