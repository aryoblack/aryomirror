use std::path::{Component, Path, PathBuf};

use rand::RngCore;

use crate::core::{AppError, AppResult};

const MAX_SERIAL_LEN: usize = 128;
const MAX_SETTING_KEY_LEN: usize = 64;
const MAX_SETTING_VAL_LEN: usize = 2048;

/// Validates an Android device serial (USB serial or host:port wireless serial).
pub fn validate_device_serial(serial: &str) -> AppResult<&str> {
    let trimmed = serial.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_SERIAL_LEN {
        return Err(AppError::Validation(
            "Device serial must be between 1 and 128 characters".to_string(),
        ));
    }

    let valid = trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '_' | '-'));

    if !valid {
        return Err(AppError::Security(
            "Device serial contains disallowed characters".to_string(),
        ));
    }

    Ok(trimmed)
}

/// Validates a TCP port number (1..=65535).
pub fn validate_port(port: u16) -> AppResult<u16> {
    if port == 0 {
        return Err(AppError::Validation("Port must be between 1 and 65535".to_string()));
    }
    Ok(port)
}

/// Validates an IPv4 address or safe hostname for wireless ADB pairing/connect.
pub fn validate_host(host: &str) -> AppResult<&str> {
    let trimmed = host.trim();
    if trimmed.is_empty() || trimmed.len() > 253 {
        return Err(AppError::Validation("Host must not be empty".to_string()));
    }

    let valid = trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'));

    if !valid || trimmed.starts_with('-') || trimmed.starts_with('.') {
        return Err(AppError::Security("Invalid host format".to_string()));
    }

    Ok(trimmed)
}

/// Validates an Android Wireless Debugging pairing code (typically 6 digits).
pub fn validate_pairing_code(code: &str) -> AppResult<&str> {
    let trimmed = code.trim();
    if trimmed.len() < 4 || trimmed.len() > 16 || !trimmed.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(AppError::Validation(
            "Pairing code must be 4 to 16 alphanumeric characters".to_string(),
        ));
    }
    Ok(trimmed)
}

/// Validates a settings key and value.
pub fn validate_setting_entry(key: &str, value: &str) -> AppResult<()> {
    if key.is_empty()
        || key.len() > MAX_SETTING_KEY_LEN
        || !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.'))
    {
        return Err(AppError::Validation("Invalid setting key".to_string()));
    }

    if value.len() > MAX_SETTING_VAL_LEN {
        return Err(AppError::Validation("Setting value exceeds maximum length".to_string()));
    }

    Ok(())
}

/// Ensures a relative path does not escape its base directory via `..` or root prefixes.
pub fn resolve_safe_subpath(base: &Path, relative: &str) -> AppResult<PathBuf> {
    let rel = Path::new(relative);
    if rel.is_absolute() {
        return Err(AppError::Security("Absolute paths are not permitted".to_string()));
    }

    let mut clean = PathBuf::new();
    for component in rel.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::Security("Path traversal is not permitted".to_string()));
            }
        }
    }

    Ok(base.join(clean))
}

/// Validates a remote Android filesystem path (must start with `/`, no `..`, no shell metacharacters).
pub fn validate_remote_android_path(remote_path: &str) -> AppResult<&str> {
    let trimmed = remote_path.trim();
    if !trimmed.starts_with('/') || trimmed.len() > 512 {
        return Err(AppError::Validation(
            "Remote Android path must start with '/' and be <= 512 characters".to_string(),
        ));
    }

    let forbidden = ['\0', ';', '&', '|', '$', '`', '\n', '\r', '"', '\'', '>', '<'];
    if trimmed.chars().any(|c| forbidden.contains(&c)) {
        return Err(AppError::Security(
            "Remote Android path contains disallowed characters".to_string(),
        ));
    }

    if trimmed.split('/').any(|seg| seg == "..") {
        return Err(AppError::Security(
            "Path traversal ('..') is not permitted in remote path".to_string(),
        ));
    }

    Ok(trimmed)
}

/// Validates a GitHub `owner/repo` slug (e.g. `aryo/AryoMirror`).
pub fn validate_github_repo(repo: &str) -> AppResult<&str> {
    let trimmed = repo.trim();
    let Some((owner, name)) = trimmed.split_once('/') else {
        return Err(AppError::Validation(
            "GitHub repository must be in 'owner/repo' format".to_string(),
        ));
    };

    if owner.is_empty() || name.is_empty() || name.contains('/') {
        return Err(AppError::Validation(
            "GitHub repository must be in 'owner/repo' format".to_string(),
        ));
    }

    let valid_part = |s: &str| {
        s.len() <= 100
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };

    if !valid_part(owner) || !valid_part(name) {
        return Err(AppError::Security(
            "GitHub repository contains disallowed characters".to_string(),
        ));
    }

    Ok(trimmed)
}

/// Validates that an update download URL is HTTPS and hosted on GitHub release domains.
pub fn validate_github_download_url(url: &str) -> AppResult<&str> {
    let trimmed = url.trim();
    let rest = trimmed.strip_prefix("https://").ok_or_else(|| {
        AppError::Security("Update URL must use HTTPS".to_string())
    })?;
    let host = rest.split('/').next().unwrap_or("");
    let allowed = matches!(
        host,
        "github.com"
            | "objects.githubusercontent.com"
            | "release-assets.githubusercontent.com"
            | "github-releases.githubusercontent.com"
    );
    if !allowed {
        return Err(AppError::Security(format!(
            "Update download host '{}' is not an official GitHub domain",
            host
        )));
    }
    Ok(trimmed)
}

/// Generates a 256-bit cryptographically random hex token for loopback stream auth.
pub fn generate_session_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_usb_and_wireless_serials() {
        assert!(validate_device_serial("R5CT123456A").is_ok());
        assert!(validate_device_serial("192.168.1.42:5555").is_ok());
        assert!(validate_device_serial("emulator-5554").is_ok());
        assert!(validate_device_serial("").is_err());
        assert!(validate_device_serial("abc; rm -rf /").is_err());
        assert!(validate_device_serial("abc && calc").is_err());
    }

    #[test]
    fn blocks_path_traversal() {
        let base = Path::new("C:\\Users\\Test\\AryoMirror");
        assert!(resolve_safe_subpath(base, "recordings/clip.mp4").is_ok());
        assert!(resolve_safe_subpath(base, "../secret.txt").is_err());
        assert!(resolve_safe_subpath(base, "C:\\Windows\\System32").is_err());
    }

    #[test]
    fn generates_unique_tokens() {
        let t1 = generate_session_token();
        let t2 = generate_session_token();
        assert_eq!(t1.len(), 64);
        assert_ne!(t1, t2);
    }

    #[test]
    fn validates_wireless_inputs() {
        assert!(validate_host("192.168.1.50").is_ok());
        assert!(validate_host("-bad-host").is_err());
        assert!(validate_port(5555).is_ok());
        assert!(validate_port(0).is_err());
        assert!(validate_pairing_code("482910").is_ok());
        assert!(validate_pairing_code("12 34").is_err());
        assert!(validate_pairing_code("12;calc").is_err());
    }

    #[test]
    fn validates_remote_android_paths() {
        assert!(validate_remote_android_path("/sdcard/Download").is_ok());
        assert!(validate_remote_android_path("/sdcard/../data").is_err());
        assert!(validate_remote_android_path("sdcard/Download").is_err());
        assert!(validate_remote_android_path("/sdcard;rm -rf /").is_err());
    }

    #[test]
    fn validates_github_repo_and_urls() {
        assert!(validate_github_repo("aryo/AryoMirror").is_ok());
        assert!(validate_github_repo("invalid").is_err());
        assert!(validate_github_repo("a/b/c").is_err());
        assert!(validate_github_repo("aryo;calc/repo").is_err());

        assert!(validate_github_download_url("https://github.com/aryo/AryoMirror/releases/download/v0.1.1/AryoMirror.exe").is_ok());
        assert!(validate_github_download_url("http://github.com/aryo/AryoMirror/releases/download/v0.1.1/AryoMirror.exe").is_err());
        assert!(validate_github_download_url("https://evil.example.com/payload.exe").is_err());
    }
}
