use serde::{Deserialize, Serialize};

pub const APP_STATUS_EVENT: &str = "aryomirror://app-status";
pub const DEVICE_LIST_CHANGED_EVENT: &str = "aryomirror://device-list-changed";
pub const SESSION_STATE_CHANGED_EVENT: &str = "aryomirror://session-state-changed";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatusPayload {
    pub phase: String,
    pub message: String,
    pub timestamp: String,
}
