//! Bookmark folder untuk panel file.

use std::sync::Arc;

use serde::Serialize;
use tauri::State;
use termul_core::bookmarks::{BookmarkStore, Bookmarks};
use termul_core::profile::ProfileStore;
use uuid::Uuid;

/// Daftar yang berlaku untuk satu host.
#[derive(Debug, Serialize)]
pub struct HostBookmarks {
    host: Vec<String>,
    shared: Vec<String>,
}

impl HostBookmarks {
    fn new(mut bookmarks: Bookmarks, host: Uuid) -> Self {
        Self {
            host: bookmarks.hosts.remove(&host).unwrap_or_default(),
            shared: bookmarks.shared,
        }
    }
}

#[tauri::command(async)]
pub fn bookmark_list(store: State<'_, BookmarkStore>, host: Uuid) -> Result<HostBookmarks, String> {
    let bookmarks = store.load().map_err(|error| error.to_string())?;
    Ok(HostBookmarks::new(bookmarks, host))
}

/// Mengganti daftar milik `host`, atau daftar bersama. Hasilnya yang benar-benar tersimpan.
#[tauri::command(async)]
pub fn bookmark_save(
    store: State<'_, BookmarkStore>,
    profiles: State<'_, Arc<ProfileStore>>,
    host: Uuid,
    shared: bool,
    paths: Vec<String>,
) -> Result<HostBookmarks, String> {
    let profiles = profiles.load().map_err(|error| error.to_string())?;
    let target = (!shared).then_some(host);
    let saved = store.set(target, paths, |id| profiles.find(id).is_some());
    let saved = saved.map_err(|error| error.to_string())?;
    Ok(HostBookmarks::new(saved, host))
}
