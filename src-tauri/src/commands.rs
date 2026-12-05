use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use tauri::State;

use crate::error::{AppError, AppResult};
use crate::repository::{ComparisonResult, RepositorySummary, SessionManager};
use crate::settings::{
    load_settings, remember_repository, update_settings, AppSettings, SettingsPatch,
};

#[tauri::command]
pub async fn open_repository(
    path: String,
    sessions: State<'_, Arc<SessionManager>>,
) -> AppResult<RepositorySummary> {
    let summary = sessions.open(PathBuf::from(&path)).await?;
    let _ = remember_repository(&summary.root, &summary.label);
    Ok(summary)
}

#[tauri::command]
pub async fn refresh_repository(
    session_id: String,
    sessions: State<'_, Arc<SessionManager>>,
) -> AppResult<RepositorySummary> {
    sessions.refresh(&session_id).await
}

#[tauri::command]
pub async fn load_comparison(
    session_id: String,
    snapshot_revision: u64,
    row_id: String,
    sessions: State<'_, Arc<SessionManager>>,
) -> AppResult<ComparisonResult> {
    sessions
        .load_comparison(&session_id, snapshot_revision, &row_id)
        .await
}

#[tauri::command]
pub fn get_settings() -> AppResult<AppSettings> {
    Ok(load_settings())
}

#[tauri::command]
pub fn update_settings_cmd(patch: SettingsPatch) -> AppResult<AppSettings> {
    update_settings(patch)
}

#[tauri::command]
pub fn close_repository(
    session_id: String,
    sessions: State<'_, Arc<SessionManager>>,
) -> AppResult<()> {
    sessions.close(&session_id)
}

#[tauri::command]
pub async fn probe_git() -> AppResult<String> {
    let git = crate::git::process::resolve_git_executable()?;
    let cwd = std::env::temp_dir();
    let output =
        crate::git::process::run_git_checked(&cwd, &["--version"]).await?;
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(format!("{} ({})", version, git.display()))
}

#[tauri::command]
pub fn open_external_url(url: String) -> AppResult<()> {
    open_https_url(&url)
}

pub(crate) fn open_https_url(url: &str) -> AppResult<()> {
    if !is_allowed_external_url(url) {
        return Err(AppError::Permission(
            "only https URLs can be opened".into(),
        ));
    }

    #[cfg(target_os = "macos")]
    {
        let status = Command::new("open")
            .arg(url)
            .status()
            .map_err(|e| AppError::Internal(e.to_string()))?;
        if !status.success() {
            return Err(AppError::Internal("failed to open URL".into()));
        }
        return Ok(());
    }

    #[cfg(not(target_os = "macos"))]
    {
        Err(AppError::Internal(
            "opening external URLs is only supported on macOS".into(),
        ))
    }
}

pub(crate) fn is_allowed_external_url(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    parsed.scheme() == "https" && parsed.host_str().is_some()
}

#[cfg(test)]
mod tests {
    use super::is_allowed_external_url;

    #[test]
    fn accepts_https_urls() {
        assert!(is_allowed_external_url("https://badcompany.dev"));
        assert!(is_allowed_external_url("https://badcompany.dev/about"));
    }

    #[test]
    fn rejects_non_https_urls() {
        assert!(!is_allowed_external_url("http://badcompany.dev"));
        assert!(!is_allowed_external_url("file:///tmp/x"));
        assert!(!is_allowed_external_url("not a url"));
        assert!(!is_allowed_external_url("javascript:alert(1)"));
    }
}
