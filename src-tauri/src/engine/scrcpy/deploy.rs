use std::path::{Path, PathBuf};

use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::core::{AppError, AppResult};
use crate::engine::scrcpy::protocol::{SCRCPY_SERVER_SHA256, SCRCPY_SERVER_VERSION};
use crate::security::validate_device_serial;
use crate::utils::hidden_command;

pub const DEVICE_SERVER_REMOTE_PATH: &str = "/data/local/tmp/scrcpy-server.jar";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrcpyLaunchConfig {
    pub max_size: u32,
    pub video_bit_rate: u32,
    pub max_fps: u32,
    pub video_codec: String,
    pub audio: bool,
    pub control: bool,
}

impl Default for ScrcpyLaunchConfig {
    fn default() -> Self {
        Self {
            max_size: 1280,
            video_bit_rate: 4_000_000,
            max_fps: 60,
            video_codec: "h264".to_string(),
            audio: true,
            control: true,
        }
    }
}

/// Locates the pinned `scrcpy-server-v2.7` binary and verifies its SHA-256 digest.
pub fn resolve_and_verify_server_binary() -> AppResult<PathBuf> {
    let mut candidates = Vec::new();

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(
                exe_dir
                    .join("resources")
                    .join("scrcpy")
                    .join("scrcpy-server-v2.7"),
            );
        }
    }

    let manifest_candidate = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("scrcpy")
        .join("scrcpy-server-v2.7");
    candidates.push(manifest_candidate);

    for path in candidates {
        if path.is_file() {
            verify_sha256(&path, SCRCPY_SERVER_SHA256)?;
            return Ok(path);
        }
    }

    Err(AppError::NotFound(
        "Pinned scrcpy-server-v2.7 binary not found in resources/scrcpy/".to_string(),
    ))
}

pub fn is_server_binary_verified() -> bool {
    resolve_and_verify_server_binary().is_ok()
}

pub fn verify_sha256(path: &Path, expected_hex: &str) -> AppResult<()> {
    let bytes = std::fs::read(path)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let actual_hex: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect();

    if actual_hex != expected_hex.to_ascii_lowercase() {
        return Err(AppError::Security(format!(
            "scrcpy-server SHA-256 mismatch: expected {}, got {}",
            expected_hex, actual_hex
        )));
    }
    Ok(())
}

/// Generates a 31-bit scrcpy session ID formatted as 8 lowercase hex characters.
pub fn generate_scid() -> String {
    let mut bytes = [0u8; 4];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let val = u32::from_be_bytes(bytes) & 0x7FFF_FFFF;
    format!("{:08x}", val)
}

/// Builds a compact `app_process` argument list for `Genymobile/scrcpy` v2.7.
///
/// Redundant defaults (`send_device_meta=true`, `send_codec_meta=true`, `send_frame_meta=true`,
/// `send_dummy_byte=true`, `control=true`, `video_codec=h264`, `video_bit_rate=8000000`) are
/// omitted so `/proc/self/cmdline` stays well below 256 bytes (fixes Samsung OMX/Codec2
/// `stack corruption detected (-fstack-protector)` crash).
pub fn build_server_shell_args(scid: &str, cfg: &ScrcpyLaunchConfig) -> Vec<String> {
    let mut args = vec![
        format!("CLASSPATH={}", DEVICE_SERVER_REMOTE_PATH),
        "app_process".to_string(),
        "/".to_string(),
        "com.genymobile.scrcpy.Server".to_string(),
        SCRCPY_SERVER_VERSION.to_string(),
        format!("scid={}", scid),
        "tunnel_forward=true".to_string(),
    ];

    if !cfg.audio {
        args.push("audio=false".to_string());
    }
    if !cfg.control {
        args.push("control=false".to_string());
    }
    if cfg.max_size > 0 {
        args.push(format!("max_size={}", cfg.max_size));
    }
    if cfg.video_bit_rate != 8_000_000 {
        args.push(format!("video_bit_rate={}", cfg.video_bit_rate));
    }
    if cfg.max_fps > 0 && cfg.max_fps != 60 {
        args.push(format!("max_fps={}", cfg.max_fps));
    }
    if matches!(cfg.video_codec.as_str(), "h265" | "av1") {
        args.push(format!("video_codec={}", cfg.video_codec));
    }

    args
}

pub fn push_server_to_device(
    adb_path: &str,
    serial: &str,
    local_server_path: &Path,
) -> AppResult<()> {
    let valid_serial = validate_device_serial(serial)?;
    let output = hidden_command(adb_path)
        .arg("-s")
        .arg(valid_serial)
        .arg("push")
        .arg(local_server_path)
        .arg(DEVICE_SERVER_REMOTE_PATH)
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Internal(format!(
            "Failed to push scrcpy-server to {}: {}",
            valid_serial,
            stderr.trim()
        )));
    }
    Ok(())
}

pub fn setup_adb_forward(
    adb_path: &str,
    serial: &str,
    local_port: u16,
    scid: &str,
) -> AppResult<()> {
    let valid_serial = validate_device_serial(serial)?;
    let local = format!("tcp:{}", local_port);
    let remote = format!("localabstract:scrcpy_{}", scid);

    let output = hidden_command(adb_path)
        .args(["-s", valid_serial, "forward", &local, &remote])
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Internal(format!(
            "Failed to forward port {} -> {}: {}",
            local,
            remote,
            stderr.trim()
        )));
    }
    Ok(())
}

pub fn remove_adb_forward(adb_path: &str, serial: &str, local_port: u16) {
    if let Ok(valid_serial) = validate_device_serial(serial) {
        let local = format!("tcp:{}", local_port);
        let _ = hidden_command(adb_path)
            .args(["-s", valid_serial, "forward", "--remove", &local])
            .output();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_pinned_scrcpy_server_binary() {
        let path = resolve_and_verify_server_binary().expect("scrcpy-server-v2.7 should exist and match SHA-256");
        assert!(path.is_file());
    }

    #[test]
    fn builds_valid_v27_server_args() {
        let args = build_server_shell_args("1a2b3c4d", &ScrcpyLaunchConfig::default());
        assert_eq!(args[4], "2.7");
        assert!(args.contains(&"scid=1a2b3c4d".to_string()));
        assert!(args.contains(&"tunnel_forward=true".to_string()));
        // Must stay under 256 bytes to avoid Samsung -fstack-protector crash
        let total_len = args.join(" ").len();
        assert!(total_len < 200, "cmdline too long: {} bytes", total_len);
    }
}
