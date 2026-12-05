pub mod commands;
pub mod error;
pub mod git;
pub mod repository;
pub mod settings;

use std::sync::Arc;

use repository::SessionManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let sessions = Arc::new(SessionManager::new());
    let settings = settings::load_settings();
    if let Some(path) = settings.git_executable_override.clone() {
        git::process::override_git_executable(std::path::PathBuf::from(path));
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(sessions)
        .invoke_handler(tauri::generate_handler![
            commands::open_repository,
            commands::refresh_repository,
            commands::load_comparison,
            commands::get_settings,
            commands::update_settings_cmd,
            commands::close_repository,
            commands::probe_git,
            commands::open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Diffroom");
}
