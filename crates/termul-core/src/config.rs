//! Preferensi aplikasi (`config.json`). Tidak boleh berisi secret.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::files::write_atomic;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Config {
    /// Id tema yang dipilih. `None` = tema bawaan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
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
