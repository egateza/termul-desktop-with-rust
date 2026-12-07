//! Command yang bisa dipanggil UI. Secret tidak boleh menjadi argumen atau hasil command.
//!
//! Command baru didaftarkan di tiga tempat: `generate_handler!`, `build.rs`, dan `capabilities/main.json`.

use serde::Serialize;
use tauri::State;
use termul_core::AppPaths;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    config_dir: String,
}

#[tauri::command]
pub fn app_info(paths: State<'_, AppPaths>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        config_dir: paths.config_dir().display().to_string(),
    }
}
