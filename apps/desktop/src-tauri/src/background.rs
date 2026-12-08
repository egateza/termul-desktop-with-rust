//! Gambar latar terminal: dari file pilihan user atau wallpaper desktop.
//!
//! Path-nya selalu dibaca dari config di sini, bukan dari argumen IPC, dan isinya hanya dikembalikan kalau memang gambar.
//! Jadi webview tidak bisa memakai command ini untuk membaca file lain (ADR 0009).

use std::path::PathBuf;
use std::sync::Arc;

use tauri::ipc::Response;
use tauri::{State, WebviewWindow};
use termul_core::config::{ConfigStore, TerminalImage};
use termul_core::image::read_image;
use termul_platform::wallpaper;
use tokio::task::spawn_blocking;

use crate::prompts::NativePrompter;

/// Lokasi gambar sesuai pengaturan. `Ok(None)` = tanpa gambar.
fn image_path(config: &ConfigStore) -> Result<Option<PathBuf>, String> {
    let settings = config.load().settings.normalized();
    match settings.terminal_image {
        TerminalImage::None => Ok(None),
        TerminalImage::File if settings.terminal_image_path.is_empty() => Ok(None),
        TerminalImage::File => Ok(Some(PathBuf::from(settings.terminal_image_path))),
        TerminalImage::Wallpaper => wallpaper::current().map(Some).ok_or_else(|| {
            "Wallpaper desktop tidak ditemukan. Mungkin desktop memakai warna polos.".to_owned()
        }),
    }
}

/// Isi file gambar latar, atau kosong kalau tanpa gambar.
#[tauri::command(async)]
pub async fn terminal_image(config: State<'_, Arc<ConfigStore>>) -> Result<Response, String> {
    let config = Arc::clone(&config);
    let bytes = spawn_blocking(move || -> Result<Vec<u8>, String> {
        match image_path(&config)? {
            Some(path) => read_image(&path).map_err(|error| error.to_string()),
            None => Ok(Vec::new()),
        }
    })
    .await
    .map_err(|_| "Gambar latar gagal dibaca".to_owned())??;
    Ok(Response::new(bytes))
}

/// Dialog "Buka file" untuk memilih gambar latar. `None` kalau dibatalkan.
#[tauri::command]
pub async fn terminal_image_pick(
    window: WebviewWindow,
    prompter: State<'_, NativePrompter>,
) -> Result<Option<String>, String> {
    let path = prompter.for_window(&window).pick_image_file().await;
    Ok(path.map(|path| path.display().to_string()))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use termul_core::config::Settings;

    use super::*;

    #[test]
    fn path_gambar_diambil_dari_config() {
        let dir = tempfile::tempdir().unwrap();
        let config = ConfigStore::new(dir.path().join("config.json"));
        assert_eq!(image_path(&config), Ok(None));

        let image = dir.path().join("latar.png");
        fs::write(&image, "x").unwrap();
        let settings = Settings {
            terminal_image: TerminalImage::File,
            terminal_image_path: image.display().to_string(),
            ..Settings::default()
        };
        config.update(|config| config.settings = settings).unwrap();

        assert_eq!(image_path(&config), Ok(Some(image)));
    }
}
