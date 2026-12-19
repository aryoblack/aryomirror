pub mod control;
pub mod deploy;
pub mod mp4_muxer;
pub mod protocol;
pub mod session;

use serde::{Deserialize, Serialize};

use crate::engine::scrcpy::deploy::is_server_binary_verified;
use crate::engine::scrcpy::protocol::{
    SCRCPY_LICENSE, SCRCPY_SERVER_VERSION, SCRCPY_UPSTREAM_REPO,
};

pub const PINNED_SCRCPY_VERSION: &str = SCRCPY_SERVER_VERSION;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrcpyEngineInfo {
    pub pinned_version: String,
    pub upstream_repo: String,
    pub license: String,
    pub server_verified: bool,
    pub protocol_ready: bool,
}

pub fn engine_info() -> ScrcpyEngineInfo {
    ScrcpyEngineInfo {
        pinned_version: SCRCPY_SERVER_VERSION.to_string(),
        upstream_repo: SCRCPY_UPSTREAM_REPO.to_string(),
        license: SCRCPY_LICENSE.to_string(),
        server_verified: is_server_binary_verified(),
        protocol_ready: true,
    }
}
