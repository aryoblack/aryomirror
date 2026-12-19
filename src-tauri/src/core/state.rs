use std::path::PathBuf;

use crate::database::Database;
use crate::engine::stream::StreamRegistry;

pub struct AppState {
    pub db: Database,
    pub db_path: PathBuf,
    pub stream_registry: StreamRegistry,
    pub started_at: String,
    pub app_version: String,
}

impl AppState {
    pub fn new(db: Database, db_path: PathBuf, app_version: String) -> Self {
        Self {
            db,
            db_path,
            stream_registry: StreamRegistry::new(),
            started_at: crate::utils::now_utc_rfc3339(),
            app_version,
        }
    }
}
