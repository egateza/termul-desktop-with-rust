//! Melihat dan menghapus host key yang dipercaya.
//!
//! Menghapus membuat host itu ditanyakan lagi seperti host baru, jadi konfirmasinya dialog native yang isinya disusun dari
//! file, bukan dari webview. Menambah key tetap hanya lewat konfirmasi fingerprint saat menyambung.

use std::sync::Arc;

use serde::Serialize;
use tauri::{State, WebviewWindow};
use termul_core::AppPaths;
use termul_core::profile::ProfileStore;
use termul_ssh::{KnownHost, KnownHosts, KnownHostsError};
use tokio::task::spawn_blocking;
use uuid::Uuid;

use crate::prompts::NativePrompter;

/// Yang disebut satu per satu di dialog konfirmasi.
const SHOWN: usize = 5;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownHostRow {
    line: String,
    hosts: Option<String>,
    marker: Option<String>,
    algorithm: String,
    fingerprint: String,
}

impl From<KnownHost> for KnownHostRow {
    fn from(entry: KnownHost) -> Self {
        Self {
            line: entry.line,
            hosts: entry.hosts,
            marker: entry.marker,
            algorithm: entry.algorithm,
            fingerprint: entry.fingerprint,
        }
    }
}

/// Pesan bawaannya untuk koneksi yang dihentikan.
fn message(error: KnownHostsError) -> String {
    match error {
        KnownHostsError::Read(error) => format!("known_hosts tidak bisa dibaca: {error}"),
        KnownHostsError::Write(error) => format!("known_hosts tidak bisa ditulis: {error}"),
        error => error.to_string(),
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    spawn_blocking(work)
        .await
        .map_err(|_| "known_hosts gagal diproses".to_owned())?
}

/// Semua host key, atau hanya yang berlaku untuk `host` dari daftar host.
#[tauri::command]
pub async fn known_host_list(
    known_hosts: State<'_, Arc<KnownHosts>>,
    profiles: State<'_, Arc<ProfileStore>>,
    host: Option<Uuid>,
) -> Result<Vec<KnownHostRow>, String> {
    let (known_hosts, profiles) = (Arc::clone(&known_hosts), Arc::clone(&profiles));
    blocking(move || {
        let found = match host {
            None => known_hosts.list(),
            Some(id) => {
                let profiles = profiles.load().map_err(|error| error.to_string())?;
                let profile = profiles.find(id).ok_or("Host tidak ditemukan")?;
                known_hosts.list_for(&profile.host, profile.port)
            }
        };
        let rows = found.map_err(message)?;
        Ok(rows.into_iter().map(KnownHostRow::from).collect())
    })
    .await
}

/// Menghapus entry setelah user menyetujuinya. Hasilnya jumlah yang dihapus, atau `None` kalau dibatalkan.
#[tauri::command]
pub async fn known_host_remove(
    window: WebviewWindow,
    known_hosts: State<'_, Arc<KnownHosts>>,
    prompter: State<'_, NativePrompter>,
    lines: Vec<String>,
) -> Result<Option<usize>, String> {
    let store = Arc::clone(&known_hosts);
    let chosen = blocking(move || {
        let mut entries = store.list().map_err(message)?;
        entries.retain(|entry| lines.contains(&entry.line));
        Ok(entries)
    })
    .await?;
    if chosen.is_empty() {
        return Ok(Some(0)); // Sudah dihapus dari tempat lain.
    }
    let dialogs = prompter.for_window(&window);
    if !dialogs.forget_host_keys(confirmation(&chosen)).await {
        return Ok(None);
    }
    let store = Arc::clone(&known_hosts);
    let removed = blocking(move || {
        let lines: Vec<_> = chosen.iter().map(|entry| entry.line.clone()).collect();
        let removed = store.remove(&lines).map_err(message)?;
        for entry in &chosen {
            log::info!("Host key dihapus: {} {}", label(entry), entry.fingerprint);
        }
        Ok(removed)
    })
    .await?;
    Ok(Some(removed))
}

#[tauri::command(async)]
pub fn known_host_open_folder(paths: State<'_, AppPaths>) -> Result<(), String> {
    termul_platform::folder::open(paths.config_dir())
        .map_err(|error| format!("Folder known_hosts tidak bisa dibuka: {error}"))
}

fn label(entry: &KnownHost) -> String {
    let hosts = entry.hosts.as_deref().unwrap_or("(nama di-hash)");
    let mut short: String = hosts.chars().take(80).collect();
    if short.len() < hosts.len() {
        short.push('…');
    }
    match &entry.marker {
        Some(marker) => format!("{marker} {short}"),
        None => short,
    }
}

fn confirmation(entries: &[KnownHost]) -> String {
    let mut text = format!("Hapus {} host key ini?\n\n", entries.len());
    for entry in entries.iter().take(SHOWN) {
        text += &format!(
            "{}\n{} {}\n\n",
            label(entry),
            entry.algorithm,
            entry.fingerprint
        );
    }
    if entries.len() > SHOWN {
        text += &format!("dan {} lainnya\n\n", entries.len() - SHOWN);
    }
    if entries
        .iter()
        .any(|entry| entry.marker.as_deref() == Some("@revoked"))
    {
        text += "Key bertanda @revoked tidak akan ditolak lagi.\n\n";
    }
    text + "Koneksi berikutnya akan menanyakan fingerprint lagi. Lakukan hanya kalau key-nya memang berubah, misalnya \
            karena server di-install ulang."
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(hosts: &str, marker: Option<&str>) -> KnownHost {
        KnownHost {
            line: format!("{hosts} key"),
            hosts: Some(hosts.to_owned()),
            marker: marker.map(str::to_owned),
            algorithm: "ssh-ed25519".to_owned(),
            fingerprint: "SHA256:abc".to_owned(),
        }
    }

    #[test]
    fn konfirmasi_menyebut_host_dan_fingerprint() {
        let text = confirmation(&[entry("srv", None)]);
        assert!(text.contains("srv\nssh-ed25519 SHA256:abc"));
        assert!(!text.contains("@revoked") && !text.contains("lainnya"));
    }

    #[test]
    fn konfirmasi_tetap_pendek_dan_memperingatkan_key_yang_dicabut() {
        let mut entries: Vec<_> = (0..7).map(|n| entry(&format!("srv{n}"), None)).collect();
        entries.push(entry(&"x".repeat(5000), Some("@revoked")));
        let text = confirmation(&entries);
        assert!(text.contains("srv4") && !text.contains("srv5"));
        assert!(text.contains("dan 3 lainnya") && text.contains("tidak akan ditolak lagi"));
        assert!(label(&entries[7]).chars().count() < 100);
    }
}
