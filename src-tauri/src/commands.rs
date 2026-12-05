use std::path::PathBuf;
use std::sync::Arc;

use tauri::State;

use crate::error::AppResult;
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
