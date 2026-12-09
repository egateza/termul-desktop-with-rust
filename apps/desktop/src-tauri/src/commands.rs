//! Command yang bisa dipanggil UI. Secret tidak boleh menjadi argumen atau hasil command.
//!
//! Command baru didaftarkan di tiga tempat: `generate_handler!`, `build.rs`, dan `capabilities/main.json`.

use std::sync::Arc;

use serde::Serialize;
use tauri::State;
use termul_core::AppPaths;
use termul_core::config::{ConfigStore, Settings, font_name};
use termul_platform::fonts;

use crate::updates::RunningVersion;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    config_dir: String,
    /// Pertama kali dibuka setelah versinya naik.
    updated: bool,
}

#[tauri::command]
pub fn app_info(paths: State<'_, AppPaths>, running: State<'_, RunningVersion>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        config_dir: paths.config_dir().display().to_string(),
        updated: running.updated,
    }
}

/// Folder `config.json`, untuk mengubah pengaturan yang sengaja tidak bisa diubah dari layar.
#[tauri::command(async)]
pub fn config_open_folder(paths: State<'_, AppPaths>) -> Result<(), String> {
    termul_platform::folder::open(paths.config_dir())
        .map_err(|error| format!("Folder config tidak bisa dibuka: {error}"))
}

#[tauri::command(async)]
pub fn settings_load(config: State<'_, Arc<ConfigStore>>) -> Settings {
    config.load().settings.normalized()
}

/// Mengembalikan nilai yang benar-benar disimpan.
#[tauri::command(async)]
pub fn settings_save(
    config: State<'_, Arc<ConfigStore>>,
    settings: Settings,
) -> Result<Settings, String> {
    let settings = settings.normalized();
    let saved = settings.clone();
    config
        .update(|config| config.settings = saved)
        .map_err(|error| error.to_string())?;
    Ok(settings)
}

#[derive(Serialize)]
pub struct Font {
    name: String,
    monospace: bool,
}

/// Font yang namanya tidak bisa disimpan di pengaturan tidak ditawarkan.
#[tauri::command(async)]
pub fn font_list() -> Result<Vec<Font>, String> {
    let installed = fonts::installed().map_err(|error| error.to_string())?;
    let usable = installed
        .into_iter()
        .filter(|font| font_name(&font.name) == font.name);
    Ok(usable
        .map(|font| Font {
            name: font.name,
            monospace: font.monospace,
        })
        .collect())
}
