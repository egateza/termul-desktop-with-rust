//! Command yang bisa dipanggil UI. Secret tidak boleh menjadi argumen atau hasil command.
//!
//! Command baru didaftarkan di tiga tempat: `generate_handler!`, `build.rs`, dan `capabilities/main.json`.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::State;
use termul_core::AppPaths;
use termul_core::config::{ConfigStore, Settings, font_name};
use termul_platform::{fonts, sound};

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
    crate::texts::set_language(&settings.language);
    crate::prompts::set_icons(settings.icons);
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

/// Bell berasal dari output server, yang tidak tepercaya: `yes $''` bisa mengirim ribuan per detik. Bunyinya dibatasi
/// supaya tidak membanjiri suara sistem.
#[derive(Default)]
pub struct BellLimit {
    last: Mutex<Option<Instant>>,
}

impl BellLimit {
    const GAP: Duration = Duration::from_millis(150);

    /// `true` kalau bell sebelumnya sudah lewat [`Self::GAP`], lalu `now` dicatat sebagai bell terakhir.
    fn allow(&self, now: Instant) -> bool {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if last.is_some_and(|previous| now.saturating_duration_since(previous) < Self::GAP) {
            return false;
        }
        *last = Some(now);
        true
    }
}

/// Teks di clipboard untuk klik kanan "tempel" di terminal, atau `None` kalau isinya bukan teks. Membaca lewat
/// webview memunculkan pertanyaan izin dari WebView2 setiap kali.
#[tauri::command]
pub async fn clipboard_text() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(termul_platform::clipboard::text)
        .await
        .map_err(|_| "Clipboard gagal dibaca".to_owned())?
        .map_err(|error| error.to_string())
}

/// Bunyi sistem untuk bell terminal. UI hanya memanggilnya kalau "Suara bell" aktif.
#[tauri::command]
pub fn terminal_bell(limit: State<'_, BellLimit>) {
    if limit.allow(Instant::now()) {
        sound::beep();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bell_yang_beruntun_hanya_berbunyi_sekali_per_jeda() {
        let limit = BellLimit::default();
        let start = Instant::now();

        assert!(limit.allow(start));
        assert!(!limit.allow(start + Duration::from_millis(10)));
        assert!(!limit.allow(start + Duration::from_millis(149)));
        assert!(limit.allow(start + Duration::from_millis(150)));
        assert!(!limit.allow(start + Duration::from_millis(200)));
    }
}
