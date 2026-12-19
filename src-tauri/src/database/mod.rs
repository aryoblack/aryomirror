pub mod migrations;
pub mod models;
pub mod repositories;

use std::path::Path;
use std::sync::Mutex;

use rusqlite::Connection;

use crate::core::{AppError, AppResult};

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> AppResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;",
        )?;

        migrations::run_migrations(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn open_in_memory() -> AppResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        migrations::run_migrations(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn with_conn<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&Connection) -> AppResult<T>,
    {
        let guard = self
            .conn
            .lock()
            .map_err(|_| AppError::Internal("Database mutex poisoned".to_string()))?;
        f(&guard)
    }

    pub fn applied_migrations_count(&self) -> AppResult<usize> {
        self.with_conn(|conn| {
            let count: i64 =
                conn.query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))?;
            Ok(count as usize)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::repositories::{
        AppLogsRepository, DeviceProfilesRepository, DevicesRepository, FavoritesRepository,
        SettingsRepository,
    };

    #[test]
    fn migrations_create_all_required_tables() {
        let db = Database::open_in_memory().expect("open in-memory db");
        assert_eq!(db.applied_migrations_count().unwrap(), 1);

        let required_tables = [
            "devices",
            "device_profiles",
            "sessions",
            "recordings",
            "transfers",
            "settings",
            "favorites",
            "app_logs",
        ];

        db.with_conn(|conn| {
            for table in required_tables {
                let exists: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
                    [table],
                    |r| r.get(0),
                )?;
                assert!(exists, "Expected table '{}' to exist", table);
            }
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn settings_and_logs_crud_work() {
        let db = Database::open_in_memory().unwrap();
        db.with_conn(|conn| {
            let saved = SettingsRepository::upsert(conn, "theme", "dark-teal")?;
            assert_eq!(saved.value, "dark-teal");

            let fetched = SettingsRepository::get(conn, "theme")?.unwrap();
            assert_eq!(fetched.value, "dark-teal");

            AppLogsRepository::insert(conn, "info", "database::tests", "Initialized", None)?;
            let logs = AppLogsRepository::recent(conn, 10)?;
            assert_eq!(logs.len(), 1);
            assert_eq!(logs[0].module, "database::tests");

            let devices = DevicesRepository::list(conn)?;
            assert!(devices.is_empty());

            let upserted = DevicesRepository::upsert(
                conn,
                "R5CT123456A",
                Some("Galaxy S23"),
                Some("SM-S911B"),
                Some("samsung"),
                Some("14"),
                Some(34),
                "usb",
                None,
                None,
            )?;
            assert_eq!(upserted.serial, "R5CT123456A");
            assert_eq!(DevicesRepository::list(conn)?.len(), 1);

            let is_fav = FavoritesRepository::toggle(conn, &upserted.id)?;
            assert!(is_fav);
            assert_eq!(FavoritesRepository::list_device_ids(conn)?, vec![upserted.id.clone()]);
            let is_fav_after = FavoritesRepository::toggle(conn, &upserted.id)?;
            assert!(!is_fav_after);

            let profile = DeviceProfilesRepository::upsert(
                conn,
                None,
                &upserted.id,
                "High Quality",
                1920,
                12_000_000,
                60,
                "h264",
                true,
            )?;
            assert_eq!(profile.profile_name, "High Quality");
            assert_eq!(DeviceProfilesRepository::list_for_device(conn, &upserted.id)?.len(), 1);
            Ok(())
        })
        .unwrap();
    }
}
