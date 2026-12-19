use std::path::PathBuf;

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::core::{AppError, AppResult, AppState};
use crate::database::repositories::AppLogsRepository;
use crate::security::{validate_github_download_url, validate_github_repo};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub release_notes: String,
    pub installer_url: Option<String>,
    pub installer_name: Option<String>,
    pub installer_size_bytes: Option<u64>,
    pub published_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    body: Option<String>,
    published_at: Option<String>,
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

fn parse_semver_tag(tag: &str) -> AppResult<Version> {
    let cleaned = tag.trim().trim_start_matches('v').trim_start_matches('V');
    Version::parse(cleaned).map_err(|e| {
        AppError::Validation(format!("Invalid semantic version '{}': {}", tag, e))
    })
}

pub async fn check_github_updates(state: &AppState, repo: &str) -> AppResult<UpdateCheckResult> {
    let valid_repo = validate_github_repo(repo)?;
    let api_url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        valid_repo
    );

    let client = reqwest::Client::builder()
        .user_agent(format!("AryoMirror/{}", state.app_version))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| AppError::Internal(format!("HTTP client error: {}", e)))?;

    let resp = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Failed to reach GitHub: {}", e)))?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(AppError::NotFound(format!(
            "No published releases found at github.com/{}",
            valid_repo
        )));
    }

    if !resp.status().is_success() {
        return Err(AppError::Internal(format!(
            "GitHub API returned status {}",
            resp.status()
        )));
    }

    let release: GitHubRelease = resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("Invalid GitHub release JSON: {}", e)))?;

    let current_ver = parse_semver_tag(&state.app_version)?;
    let latest_ver = parse_semver_tag(&release.tag_name)?;
    let update_available = latest_ver > current_ver;

    // Prefer NSIS x64 setup `.exe` asset
    let asset = release
        .assets
        .iter()
        .find(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower.ends_with("-setup.exe") || lower.ends_with(".exe")
        });

    Ok(UpdateCheckResult {
        current_version: current_ver.to_string(),
        latest_version: latest_ver.to_string(),
        update_available,
        release_url: release.html_url,
        release_notes: release.body.unwrap_or_default(),
        installer_url: asset.map(|a| a.browser_download_url.clone()),
        installer_name: asset.map(|a| a.name.clone()),
        installer_size_bytes: asset.map(|a| a.size),
        published_at: release.published_at,
    })
}

pub async fn download_and_launch_installer(
    state: &AppState,
    installer_url: &str,
    installer_name: &str,
) -> AppResult<String> {
    let valid_url = validate_github_download_url(installer_url)?;
    let safe_name: String = installer_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();

    if !safe_name.to_ascii_lowercase().ends_with(".exe") {
        return Err(AppError::Security(
            "Installer filename must end with .exe".to_string(),
        ));
    }

    let client = reqwest::Client::builder()
        .user_agent(format!("AryoMirror/{}", state.app_version))
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .map_err(|e| AppError::Internal(format!("HTTP client error: {}", e)))?;

    let resp = client
        .get(valid_url)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Download failed: {}", e)))?;

    if !resp.status().is_success() {
        return Err(AppError::Internal(format!(
            "Failed to download installer (HTTP {})",
            resp.status()
        )));
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| AppError::Internal(format!("Failed reading installer bytes: {}", e)))?;

    if bytes.len() < 2 || &bytes[..2] != b"MZ" {
        return Err(AppError::Security(
            "Downloaded file is not a valid Windows executable".to_string(),
        ));
    }

    let dest: PathBuf = std::env::temp_dir().join(&safe_name);
    std::fs::write(&dest, &bytes)?;

    let _ = state.db.with_conn(|conn| {
        AppLogsRepository::insert(
            conn,
            "info",
            "services::updater",
            &format!("Downloaded update installer to {}", dest.display()),
            None,
        )
    });

    #[cfg(windows)]
    {
        std::process::Command::new(&dest).spawn()?;
    }

    Ok(dest.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_tags() {
        let cur = parse_semver_tag("0.1.0").unwrap();
        let newer = parse_semver_tag("v0.2.0").unwrap();
        let same = parse_semver_tag("v0.1.0").unwrap();
        assert!(newer > cur);
        assert_eq!(same, cur);
    }
}
