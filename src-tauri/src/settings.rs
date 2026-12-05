use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

const SCHEMA_VERSION: u32 = 1;
const MAX_RECENT: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub schema_version: u32,
    pub appearance: Appearance,
    pub diff_mode: DiffMode,
    pub ignore_trim_whitespace: bool,
    pub collapse_unchanged: bool,
    pub recent_repositories: Vec<RecentRepository>,
    #[serde(default)]
    pub git_executable_override: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Appearance {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DiffMode {
    SideBySide,
    Inline,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentRepository {
    pub path: String,
    pub label: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            appearance: Appearance::System,
            diff_mode: DiffMode::SideBySide,
            ignore_trim_whitespace: true,
            collapse_unchanged: false,
            recent_repositories: Vec::new(),
            git_executable_override: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub appearance: Option<Appearance>,
    pub diff_mode: Option<DiffMode>,
    pub ignore_trim_whitespace: Option<bool>,
    pub collapse_unchanged: Option<bool>,
    pub git_executable_override: Option<Option<String>>,
}

fn settings_path() -> AppResult<PathBuf> {
    let base = dirs::config_dir().ok_or_else(|| {
        AppError::Internal("could not resolve config directory".into())
    })?;
    Ok(base.join("Diffroom").join("settings.json"))
}

pub fn load_settings() -> AppSettings {
    let path = match settings_path() {
        Ok(path) => path,
        Err(_) => return AppSettings::default(),
    };
    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
        Err(_) => AppSettings::default(),
    }
}

pub fn save_settings(settings: &AppSettings) -> AppResult<()> {
    let path = settings_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let raw = serde_json::to_string_pretty(settings)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, raw)?;
    fs::rename(tmp, path)?;
    Ok(())
}

pub fn update_settings(patch: SettingsPatch) -> AppResult<AppSettings> {
    let mut settings = load_settings();
    if let Some(appearance) = patch.appearance {
        settings.appearance = appearance;
    }
    if let Some(diff_mode) = patch.diff_mode {
        settings.diff_mode = diff_mode;
    }
    if let Some(value) = patch.ignore_trim_whitespace {
        settings.ignore_trim_whitespace = value;
    }
    if let Some(value) = patch.collapse_unchanged {
        settings.collapse_unchanged = value;
    }
    if let Some(value) = patch.git_executable_override {
        settings.git_executable_override = value;
    }
    settings.schema_version = SCHEMA_VERSION;
    save_settings(&settings)?;
    Ok(settings)
}

pub fn remember_repository(path: &str, label: &str) -> AppResult<AppSettings> {
    let mut settings = load_settings();
    settings
        .recent_repositories
        .retain(|item| item.path != path);
    settings.recent_repositories.insert(
        0,
        RecentRepository {
            path: path.to_string(),
            label: label.to_string(),
        },
    );
    settings.recent_repositories.truncate(MAX_RECENT);
    save_settings(&settings)?;
    Ok(settings)
}
