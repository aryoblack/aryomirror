use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::{AppError, AppResult};
use crate::security::{
    validate_device_serial, validate_host, validate_pairing_code, validate_port,
    validate_remote_android_path,
};
use crate::utils::hidden_command;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdbProbeResult {
    pub available: bool,
    pub resolved_path: Option<String>,
    pub source: String,
    pub version_line: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DeviceAuthState {
    Device,
    Unauthorized,
    Offline,
    Unknown(String),
}

impl DeviceAuthState {
    pub fn from_adb_token(token: &str) -> Self {
        match token.trim() {
            "device" => Self::Device,
            "unauthorized" => Self::Unauthorized,
            "offline" => Self::Offline,
            other => Self::Unknown(other.to_string()),
        }
    }

    pub fn is_authorized(&self) -> bool {
        matches!(self, Self::Device)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredDevice {
    pub serial: String,
    pub state: DeviceAuthState,
    pub connection_type: String,
    pub ip_address: Option<String>,
    pub port: Option<u16>,
    pub model: Option<String>,
    pub manufacturer: Option<String>,
    pub market_name: Option<String>,
    pub android_version: Option<String>,
    pub sdk_version: Option<i64>,
    pub product: Option<String>,
    pub device_codename: Option<String>,
    pub transport_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WirelessCommandResult {
    pub success: bool,
    pub target: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteFileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub permissions: String,
}

/// Resolves the ADB binary from (1) user-configured path, (2) bundled executable directory,
/// (3) Android SDK platform-tools, or (4) system PATH.
pub fn resolve_adb_binary(configured_path: Option<&str>) -> AdbProbeResult {
    let mut candidates: Vec<(PathBuf, &'static str)> = Vec::new();

    if let Some(custom) = configured_path {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            candidates.push((PathBuf::from(trimmed), "configured"));
        }
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push((exe_dir.join("adb.exe"), "bundled"));
            candidates.push((exe_dir.join("resources").join("adb").join("adb.exe"), "bundled"));
        }
    }

    let manifest_adb = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("adb")
        .join("adb.exe");
    candidates.push((manifest_adb, "bundled"));

    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        let sdk_adb = PathBuf::from(local_app_data)
            .join("Android")
            .join("Sdk")
            .join("platform-tools")
            .join("adb.exe");
        candidates.push((sdk_adb, "android-sdk"));
    }

    candidates.push((PathBuf::from("adb"), "path"));

    for (path, source) in candidates {
        let is_explicit = path.components().count() > 1;
        if is_explicit && !path.is_file() {
            continue;
        }

        if let Ok(output) = hidden_command(&path).arg("version").output() {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let first_line = stdout.lines().next().map(|s| s.trim().to_string());
                return AdbProbeResult {
                    available: true,
                    resolved_path: Some(path.to_string_lossy().to_string()),
                    source: source.to_string(),
                    version_line: first_line,
                };
            }
        }
    }

    AdbProbeResult {
        available: false,
        resolved_path: None,
        source: "not-found".to_string(),
        version_line: None,
    }
}

/// Validates a user-supplied ADB binary path before saving it to settings.
pub fn validate_adb_executable(raw_path: &str) -> AppResult<AdbProbeResult> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("ADB path cannot be empty".to_string()));
    }

    let path = Path::new(trimmed);
    if !path.is_file() {
        return Err(AppError::Validation(
            "Specified ADB path does not exist or is not a file".to_string(),
        ));
    }

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if file_name != "adb.exe" && file_name != "adb" {
        return Err(AppError::Security(
            "Executable must be named adb.exe or adb".to_string(),
        ));
    }

    let output = hidden_command(path).arg("version").output().map_err(|e| {
        AppError::Io(std::io::Error::new(
            e.kind(),
            format!("Failed to execute ADB binary: {}", e),
        ))
    })?;

    if !output.status.success() {
        return Err(AppError::Validation(
            "Binary did not respond cleanly to `adb version`".to_string(),
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let version_line = stdout.lines().next().map(|s| s.trim().to_string());
    if !stdout.contains("Android Debug Bridge") {
        return Err(AppError::Validation(
            "Executable output does not appear to be Android Debug Bridge".to_string(),
        ));
    }

    Ok(AdbProbeResult {
        available: true,
        resolved_path: Some(path.to_string_lossy().to_string()),
        source: "configured".to_string(),
        version_line,
    })
}

/// Probes the host environment for an existing `adb` binary without mutating state.
pub fn probe_adb_environment() -> AdbProbeResult {
    resolve_adb_binary(None)
}

/// Lists attached devices using `adb devices -l` and enriches authorized devices via `getprop`.
pub fn discover_devices(configured_adb_path: Option<&str>) -> AppResult<Vec<DiscoveredDevice>> {
    let probe = resolve_adb_binary(configured_adb_path);
    let adb_path = probe.resolved_path.ok_or_else(|| {
        AppError::NotFound(
            "ADB binary not found. Install Android platform-tools or configure ADB path in Settings."
                .to_string(),
        )
    })?;

    let output = hidden_command(&adb_path)
        .args(["devices", "-l"])
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Internal(format!(
            "adb devices -l failed: {}",
            stderr.trim()
        )));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut devices = parse_adb_devices_output(&stdout);

    for dev in &mut devices {
        if dev.state.is_authorized() {
            if let Ok(props) = read_device_properties(&adb_path, &dev.serial) {
                if let Some(m) = props.get("ro.product.manufacturer") {
                    dev.manufacturer = Some(m.clone());
                }
                if let Some(model) = props.get("ro.product.model") {
                    dev.model = Some(model.clone());
                }
                let market = props
                    .get("ro.product.marketname")
                    .or_else(|| props.get("ro.product.vendor.marketname"))
                    .or_else(|| props.get("ro.product.name"));
                if let Some(name) = market {
                    dev.market_name = Some(name.clone());
                }
                if let Some(ver) = props.get("ro.build.version.release") {
                    dev.android_version = Some(ver.clone());
                }
                if let Some(sdk) = props
                    .get("ro.build.version.sdk")
                    .and_then(|s| s.parse::<i64>().ok())
                {
                    dev.sdk_version = Some(sdk);
                }
            }
        }
    }

    Ok(devices)
}

/// Pairs an Android 11+ device over Wireless Debugging (`adb pair <host>:<port> <code>`).
pub fn pair_wireless_device(
    configured_adb_path: Option<&str>,
    host: &str,
    port: u16,
    pairing_code: &str,
) -> AppResult<WirelessCommandResult> {
    let valid_host = validate_host(host)?;
    let valid_port = validate_port(port)?;
    let valid_code = validate_pairing_code(pairing_code)?;
    let target = format!("{}:{}", valid_host, valid_port);

    let adb_path = require_adb_path(configured_adb_path)?;
    let output = hidden_command(&adb_path)
        .args(["pair", &target, valid_code])
        .output()?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let combined = combine_adb_output(&stdout, &stderr);

    let ok = output.status.success()
        && combined.to_ascii_lowercase().contains("successfully paired");

    if !ok {
        return Err(AppError::Internal(if combined.is_empty() {
            format!("Failed to pair with {}", target)
        } else {
            combined
        }));
    }

    Ok(WirelessCommandResult {
        success: true,
        target,
        message: combined,
    })
}

/// Connects to an Android device over TCP/IP (`adb connect <host>:<port>`).
pub fn connect_wireless_device(
    configured_adb_path: Option<&str>,
    host: &str,
    port: u16,
) -> AppResult<WirelessCommandResult> {
    let valid_host = validate_host(host)?;
    let valid_port = validate_port(port)?;
    let target = format!("{}:{}", valid_host, valid_port);

    let adb_path = require_adb_path(configured_adb_path)?;
    let output = hidden_command(&adb_path)
        .args(["connect", &target])
        .output()?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    parse_adb_connect_output(&target, output.status.success(), &stdout, &stderr)
}

/// Disconnects a wireless ADB target (`adb disconnect <serial>`).
pub fn disconnect_wireless_device(
    configured_adb_path: Option<&str>,
    serial: &str,
) -> AppResult<WirelessCommandResult> {
    let valid_serial = validate_device_serial(serial)?;
    let adb_path = require_adb_path(configured_adb_path)?;
    let output = hidden_command(&adb_path)
        .args(["disconnect", valid_serial])
        .output()?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let combined = combine_adb_output(&stdout, &stderr);

    if !output.status.success() {
        return Err(AppError::Internal(if combined.is_empty() {
            format!("Failed to disconnect {}", valid_serial)
        } else {
            combined
        }));
    }

    Ok(WirelessCommandResult {
        success: true,
        target: valid_serial.to_string(),
        message: if combined.is_empty() {
            format!("Disconnected {}", valid_serial)
        } else {
            combined
        },
    })
}

/// Switches a USB-connected device to listen for ADB over TCP/IP (`adb -s <serial> tcpip <port>`).
pub fn enable_tcpip_mode(
    configured_adb_path: Option<&str>,
    serial: &str,
    port: u16,
) -> AppResult<WirelessCommandResult> {
    let valid_serial = validate_device_serial(serial)?;
    let valid_port = validate_port(port)?;
    let port_str = valid_port.to_string();

    let adb_path = require_adb_path(configured_adb_path)?;
    let output = hidden_command(&adb_path)
        .args(["-s", valid_serial, "tcpip", &port_str])
        .output()?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let combined = combine_adb_output(&stdout, &stderr);

    if !output.status.success() {
        return Err(AppError::Internal(if combined.is_empty() {
            format!("Failed to enable TCP/IP mode on {}", valid_serial)
        } else {
            combined
        }));
    }

    Ok(WirelessCommandResult {
        success: true,
        target: valid_serial.to_string(),
        message: if combined.is_empty() {
            format!("Restarting in TCP mode port {}", valid_port)
        } else {
            combined
        },
    })
}

fn require_adb_path(configured_adb_path: Option<&str>) -> AppResult<String> {
    resolve_adb_binary(configured_adb_path)
        .resolved_path
        .ok_or_else(|| {
            AppError::NotFound(
                "ADB binary not found. Install Android platform-tools or configure ADB path in Settings."
                    .to_string(),
            )
        })
}

fn combine_adb_output(stdout: &str, stderr: &str) -> String {
    match (stdout.trim(), stderr.trim()) {
        ("", "") => String::new(),
        (s, "") => s.to_string(),
        ("", e) => e.to_string(),
        (s, e) => format!("{} ({})", s, e),
    }
}

pub fn parse_adb_connect_output(
    target: &str,
    exit_ok: bool,
    stdout: &str,
    stderr: &str,
) -> AppResult<WirelessCommandResult> {
    let combined = combine_adb_output(stdout, stderr);
    let lower = combined.to_ascii_lowercase();

    let is_connected = exit_ok
        && (lower.contains("connected to ") || lower.contains("already connected to "))
        && !lower.contains("unable to connect")
        && !lower.contains("failed to connect")
        && !lower.contains("cannot connect");

    if !is_connected {
        return Err(AppError::Internal(if combined.is_empty() {
            format!("Unable to connect to {}", target)
        } else {
            combined
        }));
    }

    Ok(WirelessCommandResult {
        success: true,
        target: target.to_string(),
        message: combined,
    })
}

/// Captures a PNG screenshot from `serial` via `adb exec-out screencap -p` and writes it to `output_path`.
pub fn capture_device_screenshot(
    configured_adb_path: Option<&str>,
    serial: &str,
    output_path: &Path,
) -> AppResult<u64> {
    let valid_serial = validate_device_serial(serial)?;
    let adb_path = require_adb_path(configured_adb_path)?;

    let output = hidden_command(&adb_path)
        .args(["-s", valid_serial, "exec-out", "screencap", "-p"])
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Internal(format!(
            "Screenshot failed on {}: {}",
            valid_serial,
            stderr.trim()
        )));
    }

    const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if output.stdout.len() < 8 || &output.stdout[..8] != PNG_MAGIC {
        return Err(AppError::Internal(
            "Device did not return a valid PNG screenshot".to_string(),
        ));
    }

    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(output_path, &output.stdout)?;
    Ok(output.stdout.len() as u64)
}

/// Lists files in a remote Android directory via `adb shell ls -la <remote_path>/`.
pub fn list_remote_directory(
    configured_adb_path: Option<&str>,
    serial: &str,
    remote_path: &str,
) -> AppResult<Vec<RemoteFileEntry>> {
    let valid_serial = validate_device_serial(serial)?;
    let valid_remote = validate_remote_android_path(remote_path)?;
    let adb_path = require_adb_path(configured_adb_path)?;

    // Append trailing `/` so Android symlinks like `/sdcard` dereference to their directory contents.
    let dir_arg = if valid_remote == "/" {
        "/".to_string()
    } else {
        format!("{}/", valid_remote.trim_end_matches('/'))
    };

    let output = hidden_command(&adb_path)
        .args(["-s", valid_serial, "shell", "ls", "-la", &dir_arg])
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Internal(format!(
            "Failed to list {}: {}",
            valid_remote,
            stderr.trim()
        )));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_ls_la_output(valid_remote, &stdout))
}

pub fn parse_ls_la_output(base_dir: &str, stdout: &str) -> Vec<RemoteFileEntry> {
    let mut entries = Vec::new();
    let trimmed_base = base_dir.trim_end_matches('/');

    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("total ") {
            continue;
        }

        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 8 {
            continue;
        }

        let perms = parts[0];
        let is_dir = perms.starts_with('d') || perms.starts_with('l');
        let size_bytes = parts[4].parse::<u64>().unwrap_or(0);
        // Toybox `ls -la` puts date (YYYY-MM-DD) and time (HH:MM) at indices 5, 6, name at 7+
        let raw_name = parts[7..].join(" ");
        let name = raw_name
            .split(" -> ")
            .next()
            .unwrap_or(&raw_name)
            .to_string();

        if name == "." || name == ".." || name.is_empty() {
            continue;
        }

        let full_path = if name.starts_with('/') {
            name.clone()
        } else if trimmed_base.is_empty() {
            format!("/{}", name)
        } else {
            format!("{}/{}", trimmed_base, name)
        };

        entries.push(RemoteFileEntry {
            name,
            path: full_path,
            is_dir,
            size_bytes,
            permissions: perms.to_string(),
        });
    }

    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    entries
}

/// Pushes a local file to a remote Android path via `adb push`.
pub fn push_local_file(
    configured_adb_path: Option<&str>,
    serial: &str,
    local_path: &Path,
    remote_path: &str,
) -> AppResult<u64> {
    let valid_serial = validate_device_serial(serial)?;
    let valid_remote = validate_remote_android_path(remote_path)?;
    if !local_path.is_file() {
        return Err(AppError::Validation(
            "Local source path does not exist or is not a file".to_string(),
        ));
    }

    let size_bytes = std::fs::metadata(local_path)?.len();
    let adb_path = require_adb_path(configured_adb_path)?;

    let output = hidden_command(&adb_path)
        .arg("-s")
        .arg(valid_serial)
        .arg("push")
        .arg(local_path)
        .arg(valid_remote)
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Internal(format!(
            "adb push failed: {}",
            stderr.trim()
        )));
    }

    Ok(size_bytes)
}

/// Pulls a remote Android file to a local path via `adb pull`.
pub fn pull_remote_file(
    configured_adb_path: Option<&str>,
    serial: &str,
    remote_path: &str,
    local_path: &Path,
) -> AppResult<u64> {
    let valid_serial = validate_device_serial(serial)?;
    let valid_remote = validate_remote_android_path(remote_path)?;
    let adb_path = require_adb_path(configured_adb_path)?;

    if let Some(parent) = local_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let output = hidden_command(&adb_path)
        .arg("-s")
        .arg(valid_serial)
        .arg("pull")
        .arg(valid_remote)
        .arg(local_path)
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Internal(format!(
            "adb pull failed: {}",
            stderr.trim()
        )));
    }

    let size_bytes = std::fs::metadata(local_path)?.len();
    Ok(size_bytes)
}

/// Installs an APK file on `serial` via `adb install -r <local_path>`.
pub fn install_apk_file(
    configured_adb_path: Option<&str>,
    serial: &str,
    local_path: &Path,
) -> AppResult<String> {
    let valid_serial = validate_device_serial(serial)?;
    if !local_path.is_file() {
        return Err(AppError::Validation(
            "APK path does not exist or is not a file".to_string(),
        ));
    }

    let ext = local_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "apk" {
        return Err(AppError::Validation("File must have .apk extension".to_string()));
    }

    let adb_path = require_adb_path(configured_adb_path)?;
    let output = hidden_command(&adb_path)
        .arg("-s")
        .arg(valid_serial)
        .arg("install")
        .arg("-r")
        .arg(local_path)
        .output()?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let combined = combine_adb_output(&stdout, &stderr);

    if !output.status.success() || !stdout.contains("Success") {
        return Err(AppError::Internal(if combined.is_empty() {
            "APK installation failed".to_string()
        } else {
            combined
        }));
    }

    Ok(combined)
}

/// Parses `adb devices -l` stdout into structured `DiscoveredDevice` records.
pub fn parse_adb_devices_output(stdout: &str) -> Vec<DiscoveredDevice> {
    let mut result = Vec::new();

    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with("List of devices attached")
            || line.starts_with('*')
        {
            continue;
        }

        let mut parts = line.split_whitespace();
        let Some(raw_serial) = parts.next() else {
            continue;
        };
        let Some(raw_state) = parts.next() else {
            continue;
        };

        if validate_device_serial(raw_serial).is_err() {
            continue;
        }

        let mut product = None;
        let mut model = None;
        let mut device_codename = None;
        let mut transport_id = None;

        for token in parts {
            if let Some((k, v)) = token.split_once(':') {
                let clean_val = v.replace('_', " ");
                match k {
                    "product" => product = Some(clean_val),
                    "model" => model = Some(clean_val),
                    "device" => device_codename = Some(v.to_string()),
                    "transport_id" => transport_id = Some(v.to_string()),
                    _ => {}
                }
            }
        }

        let (connection_type, ip_address, port) = infer_connection_kind(raw_serial);

        result.push(DiscoveredDevice {
            serial: raw_serial.to_string(),
            state: DeviceAuthState::from_adb_token(raw_state),
            connection_type,
            ip_address,
            port,
            model,
            manufacturer: None,
            market_name: None,
            android_version: None,
            sdk_version: None,
            product,
            device_codename,
            transport_id,
        });
    }

    result
}

fn infer_connection_kind(serial: &str) -> (String, Option<String>, Option<u16>) {
    if let Some((host, port_str)) = serial.rsplit_once(':') {
        if let Ok(port) = port_str.parse::<u16>() {
            return ("wireless".to_string(), Some(host.to_string()), Some(port));
        }
    }
    ("usb".to_string(), None, None)
}

fn read_device_properties(adb_path: &str, serial: &str) -> AppResult<HashMap<String, String>> {
    validate_device_serial(serial)?;
    let output = hidden_command(adb_path)
        .args(["-s", serial, "shell", "getprop"])
        .output()?;

    if !output.status.success() {
        return Err(AppError::Internal("Failed to read device getprop".to_string()));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_getprop_output(&stdout))
}

pub fn parse_getprop_output(stdout: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix('[') {
            if let Some((key, val_part)) = rest.split_once("]: [") {
                if let Some(val) = val_part.strip_suffix(']') {
                    if !val.is_empty() {
                        map.insert(key.to_string(), val.to_string());
                    }
                }
            }
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_adb_devices_l_output() {
        let sample = "\
List of devices attached
* daemon not running; starting now at tcp:5037
* daemon started successfully
R5CT123456A            device product:dm1qxxx model:SM_S911B device:dm1q transport_id:1
192.168.1.45:5555      unauthorized transport_id:2
emulator-5554          offline product:sdk_gphone64_x86_64 model:sdk_gphone64_x86_64 device:emu64xa transport_id:3
";

        let devices = parse_adb_devices_output(sample);
        assert_eq!(devices.len(), 3);

        assert_eq!(devices[0].serial, "R5CT123456A");
        assert_eq!(devices[0].state, DeviceAuthState::Device);
        assert_eq!(devices[0].connection_type, "usb");
        assert_eq!(devices[0].model.as_deref(), Some("SM S911B"));
        assert_eq!(devices[0].transport_id.as_deref(), Some("1"));

        assert_eq!(devices[1].serial, "192.168.1.45:5555");
        assert_eq!(devices[1].state, DeviceAuthState::Unauthorized);
        assert_eq!(devices[1].connection_type, "wireless");
        assert_eq!(devices[1].ip_address.as_deref(), Some("192.168.1.45"));
        assert_eq!(devices[1].port, Some(5555));

        assert_eq!(devices[2].serial, "emulator-5554");
        assert_eq!(devices[2].state, DeviceAuthState::Offline);
    }

    #[test]
    fn parses_getprop_output() {
        let sample = "\
[ro.product.manufacturer]: [samsung]
[ro.product.model]: [SM-S911B]
[ro.build.version.release]: [14]
[ro.build.version.sdk]: [34]
[empty.prop]: []
";
        let props = parse_getprop_output(sample);
        assert_eq!(props.get("ro.product.manufacturer").map(String::as_str), Some("samsung"));
        assert_eq!(props.get("ro.product.model").map(String::as_str), Some("SM-S911B"));
        assert_eq!(props.get("ro.build.version.release").map(String::as_str), Some("14"));
        assert_eq!(props.get("ro.build.version.sdk").map(String::as_str), Some("34"));
        assert!(!props.contains_key("empty.prop"));
    }

    #[test]
    fn parses_adb_connect_responses() {
        let ok = parse_adb_connect_output("192.168.1.45:5555", true, "connected to 192.168.1.45:5555\n", "");
        assert!(ok.is_ok());

        let already = parse_adb_connect_output(
            "192.168.1.45:5555",
            true,
            "already connected to 192.168.1.45:5555\n",
            "",
        );
        assert!(already.is_ok());

        let failed = parse_adb_connect_output(
            "192.168.1.45:5555",
            true,
            "cannot connect to 192.168.1.45:5555: No connection could be made\n",
            "",
        );
        assert!(failed.is_err());
    }

    #[test]
    fn parses_ls_la_directory_listing() {
        let sample = "\
total 24
drwxrwx--x 4 root sdcard_rw 4096 2026-12-18 10:00 Download
-rw-rw---- 1 root sdcard_rw 1048576 2026-12-18 09:30 photo.jpg
";
        let entries = parse_ls_la_output("/sdcard", sample);
        assert_eq!(entries.len(), 2);
        assert!(entries[0].is_dir);
        assert_eq!(entries[0].name, "Download");
        assert_eq!(entries[0].path, "/sdcard/Download");
        assert!(!entries[1].is_dir);
        assert_eq!(entries[1].size_bytes, 1_048_576);
    }
}
