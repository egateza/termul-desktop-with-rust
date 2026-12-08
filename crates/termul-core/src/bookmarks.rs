//! Folder server yang sering dibuka (`bookmarks.json`): daftar bersama untuk semua host, dan daftar per host.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::{fs, io};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::files::write_atomic;

const MAX_BOOKMARKS: usize = 200;
const MAX_PATH: usize = 4096;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bookmarks {
    pub shared: Vec<String>,
    pub hosts: BTreeMap<Uuid, Vec<String>>,
}

#[derive(Debug, thiserror::Error)]
pub enum BookmarkError {
    #[error("Bookmark gagal disimpan: {0}")]
    Write(#[source] io::Error),
    #[error("Bookmark gagal dibaca: {0}")]
    Read(#[source] io::Error),
}

#[derive(Debug)]
pub struct BookmarkStore {
    path: PathBuf,
    writing: Mutex<()>,
}

impl BookmarkStore {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            writing: Mutex::new(()),
        }
    }

    /// Kosong kalau belum ada. File yang rusak disisihkan sebagai `bookmarks.json.rusak`.
    pub fn load(&self) -> Result<Bookmarks, BookmarkError> {
        match fs::read(&self.path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(bookmarks) => Ok(bookmarks),
                Err(_) => {
                    fs::rename(&self.path, self.path.with_extension("json.rusak"))
                        .map_err(BookmarkError::Read)?;
                    Ok(Bookmarks::default())
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Bookmarks::default()),
            Err(error) => Err(BookmarkError::Read(error)),
        }
    }

    /// Mengganti daftar milik `host`, atau daftar bersama kalau `None`. Daftar host yang tidak lagi `is_known` dibuang.
    pub fn set(
        &self,
        host: Option<Uuid>,
        paths: Vec<String>,
        is_known: impl Fn(Uuid) -> bool,
    ) -> Result<Bookmarks, BookmarkError> {
        let _guard = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut bookmarks = self.load()?;
        let paths = clean(paths);
        match host {
            None => bookmarks.shared = paths,
            Some(host) => {
                bookmarks.hosts.insert(host, paths);
            }
        }
        bookmarks
            .hosts
            .retain(|host, paths| !paths.is_empty() && is_known(*host));
        let bytes = serde_json::to_vec_pretty(&bookmarks)
            .map_err(|error| BookmarkError::Write(error.into()))?;
        write_atomic(&self.path, &bytes).map_err(BookmarkError::Write)?;
        Ok(bookmarks)
    }
}

/// Hanya path absolut, tanpa duplikat, dengan urutan dari user.
fn clean(paths: Vec<String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for path in paths {
        let is_valid = path.starts_with('/') && path.len() <= MAX_PATH && !path.contains('\0');
        if is_valid && !kept.contains(&path) && kept.len() < MAX_BOOKMARKS {
            kept.push(path);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    const DB: Uuid = Uuid::from_u128(1);
    const WEB: Uuid = Uuid::from_u128(2);

    fn texts(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| (*path).to_owned()).collect()
    }

    #[test]
    fn daftar_per_host_dan_bersama_terpisah() {
        let dir = tempfile::tempdir().unwrap();
        let store = BookmarkStore::new(dir.path().join("bookmarks.json"));
        assert_eq!(store.load().unwrap(), Bookmarks::default());

        let paths = texts(&["/srv", "/etc", "/srv", "relatif", "", "/a\0b"]);
        store.set(None, paths, |_| true).unwrap();
        store.set(Some(DB), texts(&["/db"]), |_| true).unwrap();
        store.set(Some(WEB), texts(&["/web"]), |_| true).unwrap();

        let saved = store.load().unwrap();
        assert_eq!(saved.shared, ["/srv", "/etc"]);
        assert_eq!(saved.hosts[&DB], ["/db"]);

        // Daftar kosong dan host yang sudah dihapus tidak disimpan.
        let left = store.set(Some(DB), Vec::new(), |host| host != WEB).unwrap();
        assert!(left.hosts.is_empty());
        assert_eq!(left, store.load().unwrap());
    }

    #[test]
    fn file_yang_rusak_disisihkan() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bookmarks.json");
        fs::write(&path, "{").unwrap();
        let store = BookmarkStore::new(path);
        store.set(None, texts(&["/srv"]), |_| true).unwrap();
        assert_eq!(store.load().unwrap().shared, ["/srv"]);
        assert!(dir.path().join("bookmarks.json.rusak").exists());
    }
}
