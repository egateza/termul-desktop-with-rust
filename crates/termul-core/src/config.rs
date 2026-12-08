//! Preferensi aplikasi (`config.json`). Tidak boleh berisi secret.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::files::write_atomic;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Backdrop {
    #[default]
    None,
    Blur,
    Acrylic,
    Mica,
}

/// Paket ikon UI. Nilai yang tidak dikenal, misalnya dari versi yang lebih baru, kembali ke bawaan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IconPack {
    Flat,
    #[default]
    #[serde(other)]
    Line,
}

/// Tampilan terminal dan window. Nilai di luar batas dirapikan [`Settings::normalized`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Font terminal yang terpasang di OS. Kosong = font bawaan.
    pub font: String,
    pub font_size: u32,
    /// Font window di luar terminal. Kosong = mengikuti tema.
    pub ui_font: String,
    /// `None` = mengikuti tema.
    pub ui_font_size: Option<u32>,
    /// Baris yang disimpan di atas layar, per tab.
    pub scrollback: u32,
    pub backdrop: Backdrop,
    /// Persen.
    pub opacity: u32,
    /// Tag bahasa UI seperti `id` atau `en`. Daftar bahasanya ada di UI, yang memakai bahasa acuan untuk tag lain.
    pub language: String,
    pub icons: IconPack,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            font: String::new(),
            font_size: 14,
            ui_font: String::new(),
            ui_font_size: None,
            scrollback: 10_000,
            backdrop: Backdrop::None,
            opacity: 70,
            language: "id".to_owned(),
            icons: IconPack::Line,
        }
    }
}

impl Settings {
    #[must_use]
    pub fn normalized(self) -> Self {
        Self {
            font: font_name(&self.font),
            font_size: self.font_size.clamp(8, 32),
            ui_font: font_name(&self.ui_font),
            ui_font_size: self.ui_font_size.map(|size| size.clamp(11, 18)),
            scrollback: self.scrollback.clamp(100, 100_000),
            backdrop: self.backdrop,
            opacity: self.opacity.min(100),
            language: self
                .language
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                .take(16)
                .collect(),
            icons: self.icons,
        }
    }
}

/// Namanya masuk ke CSS di antara tanda kutip, jadi hanya karakter yang wajar untuk nama font yang dipertahankan.
pub fn font_name(name: &str) -> String {
    let allowed = |c: &char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '+' | '&');
    let name: String = name.chars().filter(allowed).take(64).collect();
    name.trim().to_owned()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Config {
    /// Id tema yang dipilih. `None` = tema bawaan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(default)]
    pub settings: Settings,
    /// Field dari versi aplikasi yang lebih baru; dipertahankan saat disimpan.
    #[serde(flatten)]
    other: Map<String, Value>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("Pengaturan gagal disimpan: {0}")]
    Write(#[source] io::Error),
    #[error("Pengaturan gagal dibaca, jadi tidak ditimpa: {0}")]
    Read(#[source] io::Error),
}

#[derive(Debug)]
pub struct ConfigStore {
    path: PathBuf,
    writing: Mutex<()>,
}

impl ConfigStore {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            writing: Mutex::new(()),
        }
    }

    /// Config yang belum ada atau rusak menghasilkan nilai default, supaya aplikasi tetap bisa dibuka.
    pub fn load(&self) -> Config {
        fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Membaca, mengubah, lalu menyimpan. File yang rusak disimpan dulu sebagai `config.json.rusak`.
    pub fn update(&self, change: impl FnOnce(&mut Config)) -> Result<(), ConfigError> {
        let _guard = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut config = match fs::read(&self.path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(config) => config,
                Err(_) => {
                    fs::rename(&self.path, self.path.with_extension("json.rusak"))
                        .map_err(ConfigError::Write)?;
                    Config::default()
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => Config::default(),
            Err(error) => return Err(ConfigError::Read(error)),
        };
        change(&mut config);
        let bytes =
            serde_json::to_vec_pretty(&config).map_err(|error| ConfigError::Write(error.into()))?;
        write_atomic(&self.path, &bytes).map_err(ConfigError::Write)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perubahan_tersimpan_dan_field_tak_dikenal_dipertahankan() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, r#"{"theme":"nord","masaDepan":{"a":1}}"#).unwrap();
        let store = ConfigStore::new(path.clone());

        store.update(|c| c.theme = Some("dracula".into())).unwrap();

        assert_eq!(store.load().theme.as_deref(), Some("dracula"));
        assert!(fs::read_to_string(path).unwrap().contains("masaDepan"));
    }

    #[test]
    fn pengaturan_yang_tidak_wajar_dirapikan() {
        let json = r#"{"font":" Fira Code\"; x:url(a) ","fontSize":900,"scrollback":0,"opacity":101,
                "language":"en\" x","uiFont":"Inter\\","uiFontSize":99,"icons":"dari-versi-baru"}"#;
        let settings: Settings = serde_json::from_str(json).unwrap();

        let expected = Settings {
            font: "Fira Code xurla".into(),
            font_size: 32,
            ui_font: "Inter".into(),
            ui_font_size: Some(18),
            scrollback: 100,
            backdrop: Backdrop::None,
            opacity: 100,
            language: "enx".into(),
            icons: IconPack::Line,
        };
        assert_eq!(settings.normalized(), expected);
        assert_eq!(Settings::default().normalized(), Settings::default());
    }

    #[test]
    fn config_rusak_memakai_default_dan_isinya_disimpan() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, "{ rusak").unwrap();
        let store = ConfigStore::new(path);

        assert_eq!(store.load(), Config::default());
        store.update(|c| c.theme = Some("nord".into())).unwrap();

        let backup = fs::read_to_string(dir.path().join("config.json.rusak")).unwrap();
        assert_eq!(backup, "{ rusak");
        assert_eq!(store.load().theme.as_deref(), Some("nord"));
    }
}
