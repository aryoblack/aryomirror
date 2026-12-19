use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingEntry {
    pub key: String,
    pub value: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLogEntry {
    pub id: i64,
    pub level: String,
    pub module: String,
    pub message: String,
    pub context_json: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRecord {
    pub id: String,
    pub serial: String,
    pub name: Option<String>,
    pub model: Option<String>,
    pub manufacturer: Option<String>,
    pub android_version: Option<String>,
    pub sdk_version: Option<i64>,
    pub connection_type: String,
    pub ip_address: Option<String>,
    pub port: Option<i64>,
    pub last_seen_at: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaRecord {
    pub id: String,
    pub session_id: Option<String>,
    pub device_id: String,
    pub media_type: String,
    pub file_path: String,
    pub file_size_bytes: i64,
    pub duration_ms: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferRecord {
    pub id: String,
    pub device_id: String,
    pub direction: String,
    pub local_path: String,
    pub remote_path: String,
    pub file_size_bytes: i64,
    pub status: String,
    pub error_message: Option<String>,
    pub started_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceProfileRecord {
    pub id: String,
    pub device_id: String,
    pub profile_name: String,
    pub max_size: i64,
    pub video_bit_rate: i64,
    pub max_fps: i64,
    pub video_codec: String,
    pub audio_enabled: bool,
    pub stay_awake: bool,
    pub turn_screen_off: bool,
    pub is_default: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionHistoryRecord {
    pub id: String,
    pub device_id: String,
    pub device_name: Option<String>,
    pub serial: Option<String>,
    pub connection_type: String,
    pub status: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub error_message: Option<String>,
}
