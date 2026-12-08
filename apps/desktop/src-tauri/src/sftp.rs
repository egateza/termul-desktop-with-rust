//! Panel file: melihat isi folder di server dan mengunduhnya, lewat koneksi SSH tab itu.
//!
//! Webview hanya menyebut path di server. Folder lokal selalu dari dialog native, jadi webview tidak bisa menentukan di
//! mana sebuah file ditulis (ADR 0011).

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{State, WebviewWindow};
use termul_sftp::{Entry, Kind, Listing, Sftp, SftpError};
use termul_ssh::{Connection, SshError};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

use crate::prompts::NativePrompter;
use crate::ssh::Sessions;

const PROGRESS_INTERVAL: Duration = Duration::from_millis(200);
/// Transfer per tab, termasuk yang masih menunggu giliran.
const MAX_TRANSFERS: usize = 20;
/// Item yang dilewati dan disebut satu per satu ke UI.
const MAX_SKIPPED_SHOWN: usize = 100;
const NOT_CONNECTED: &str = "Tab belum tersambung";

#[derive(Debug, thiserror::Error)]
enum FilesError {
    #[error("{NOT_CONNECTED}")]
    NotConnected,
    #[error(transparent)]
    Ssh(#[from] SshError),
    #[error(transparent)]
    Sftp(#[from] SftpError),
}

struct Online {
    /// Lemah: pemilik koneksi tetap task tab, dan panel file tidak boleh menahannya.
    connection: Weak<Connection>,
    /// Untuk log.
    address: String,
    directory: Option<String>,
}

/// Panel file satu koneksi. Menyambung ulang membuat yang baru.
#[derive(Default)]
pub struct Files {
    online: OnceLock<Online>,
    /// Channel untuk melihat isi folder, dibuka saat pertama dibutuhkan.
    browser: Mutex<Option<Arc<Sftp>>>,
    /// Satu transfer pada satu waktu. Yang lain menunggu sesuai urutan.
    turn: Mutex<()>,
    transfers: StdMutex<HashMap<u32, CancellationToken>>,
    closed: CancellationToken,
}

impl Files {
    pub fn connected(
        &self,
        connection: &Arc<Connection>,
        address: String,
        directory: Option<String>,
    ) {
        // Hanya dipanggil sekali per koneksi.
        let _ = self.online.set(Online {
            connection: Arc::downgrade(connection),
            address,
            directory,
        });
    }

    /// Menghentikan semua pekerjaan. Dipanggil sebelum koneksinya ditutup.
    pub fn close(&self) {
        self.closed.cancel();
    }

    fn online(&self) -> Result<&Online, FilesError> {
        self.online
            .get()
            .filter(|_| !self.closed.is_cancelled())
            .ok_or(FilesError::NotConnected)
    }

    async fn open(&self) -> Result<Sftp, FilesError> {
        let connection = self.online()?.connection.upgrade();
        let connection = connection.ok_or(FilesError::NotConnected)?;
        Ok(Sftp::open(connection.open_sftp().await?).await?)
    }

    async fn browser(&self) -> Result<Arc<Sftp>, FilesError> {
        let mut browser = self.browser.lock().await;
        if let Some(sftp) = &*browser {
            return Ok(Arc::clone(sftp));
        }
        let sftp = Arc::new(self.open().await?);
        *browser = Some(Arc::clone(&sftp));
        Ok(sftp)
    }

    /// Server bisa menutup channel SFTP yang lama tidak dipakai, jadi dicoba sekali lagi dengan channel baru.
    async fn list(&self, path: Option<&str>) -> Result<Folder, FilesError> {
        let sftp = self.browser().await?;
        match self.list_with(&sftp, path).await {
            Err(FilesError::Sftp(SftpError::Closed)) => {
                let mut browser = self.browser.lock().await;
                // Bisa sudah diganti permintaan lain.
                if browser.as_ref().is_some_and(|old| Arc::ptr_eq(old, &sftp)) {
                    *browser = None;
                }
                drop(browser);
                drop(sftp);
                self.list_with(&*self.browser().await?, path).await
            }
            result => result,
        }
    }

    async fn list_with(&self, sftp: &Sftp, path: Option<&str>) -> Result<Folder, FilesError> {
        if let Some(path) = path {
            return Ok(read_folder(sftp, path).await?);
        }
        if let Some(directory) = &self.online()?.directory {
            match read_folder(sftp, directory).await {
                Ok(folder) => return Ok(folder),
                Err(error @ (SftpError::Closed | SftpError::TimedOut)) => return Err(error.into()),
                // Folder awal di profil bisa sudah dihapus; folder home masih berguna.
                Err(error) => log::warn!("Folder awal tidak bisa dibuka. {error}"),
            }
        }
        Ok(read_folder(sftp, ".").await?)
    }

    fn transfers(&self) -> MutexGuard<'_, HashMap<u32, CancellationToken>> {
        self.transfers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn begin(&self, id: u32) -> Result<Transfer<'_>, String> {
        self.online().map_err(|error| error.to_string())?;
        let mut transfers = self.transfers();
        if transfers.len() >= MAX_TRANSFERS || transfers.contains_key(&id) {
            return Err(format!("Paling banyak {MAX_TRANSFERS} transfer per tab"));
        }
        let cancelled = self.closed.child_token();
        transfers.insert(id, cancelled.clone());
        Ok(Transfer {
            files: self,
            id,
            cancelled,
        })
    }

    fn cancel(&self, id: u32) {
        if let Some(transfer) = self.transfers().get(&id) {
            transfer.cancel();
        }
    }
}

/// Terdaftar selama berjalan, supaya bisa dibatalkan.
struct Transfer<'a> {
    files: &'a Files,
    id: u32,
    cancelled: CancellationToken,
}

impl Drop for Transfer<'_> {
    fn drop(&mut self) {
        self.files.transfers().remove(&self.id);
    }
}

impl Transfer<'_> {
    /// `None` kalau dibatalkan user. Men-drop `work` menghentikannya dan menghapus file sementaranya.
    async fn run<T>(
        &self,
        work: impl Future<Output = Result<Option<T>, FilesError>>,
    ) -> Result<Option<T>, FilesError> {
        tokio::select! {
            biased;
            () = self.cancelled.cancelled() => {
                if self.files.closed.is_cancelled() {
                    Err(SshError::Disconnected.into())
                } else {
                    Ok(None)
                }
            }
            result = work => result,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    /// Absolut, tanpa symlink.
    path: String,
    entries: Vec<FolderEntry>,
    truncated: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FolderEntry {
    name: String,
    kind: &'static str,
    link: bool,
    size: u64,
    modified: Option<u32>,
    mode: Option<u32>,
    owner: String,
    group: String,
}

impl From<Entry> for FolderEntry {
    fn from(entry: Entry) -> Self {
        Self {
            name: entry.name,
            kind: match entry.kind {
                Kind::File => "file",
                Kind::Directory => "directory",
                Kind::Other => "other",
            },
            link: entry.link,
            size: entry.size,
            modified: entry.modified,
            mode: entry.mode,
            owner: entry.owner,
            group: entry.group,
        }
    }
}

async fn read_folder(sftp: &Sftp, path: &str) -> Result<Folder, SftpError> {
    let path = sftp.canonicalize(from_home(path)).await?;
    let Listing { entries, truncated } = sftp.list(&path).await?;
    Ok(Folder {
        path,
        entries: entries.into_iter().map(FolderEntry::from).collect(),
        truncated,
    })
}

/// SFTP tidak mengenal `~`, tetapi menghitung path relatif dari folder home.
fn from_home(path: &str) -> &str {
    match path.strip_prefix('~') {
        Some("") => ".",
        Some(rest) => match rest
            .strip_prefix('/')
            .map(|rest| rest.trim_start_matches('/'))
        {
            Some("") => ".",
            Some(rest) => rest,
            None => path,
        },
        None => path,
    }
}

/// Isi folder di server. Tanpa `path`, folder awal dari profil atau folder home.
#[tauri::command]
pub async fn sftp_list(
    sessions: State<'_, Sessions>,
    id: u32,
    path: Option<String>,
) -> Result<Folder, String> {
    let files = sessions.files(id)?;
    let result = tokio::select! {
        biased;
        () = files.closed.cancelled() => Err(FilesError::NotConnected),
        result = files.list(path.as_deref()) => result,
    };
    result.map_err(|error| error.to_string())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Progress {
    /// Folder tujuan sudah dipilih, dan transfer ini menunggu giliran.
    Waiting,
    /// Menghitung isi folder.
    Preparing,
    Copying {
        done: u64,
        total: u64,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Downloaded {
    files: usize,
    bytes: u64,
    folder: String,
    /// Yang tidak ikut terunduh; daftarnya bisa lebih pendek dari `skipped_count`.
    skipped: Vec<String>,
    skipped_count: usize,
}

/// Mengunduh `paths` ke folder yang dipilih user. `None` kalau dibatalkan. `transfer` adalah nomor dari UI untuk
/// [`sftp_cancel`].
#[tauri::command]
pub async fn sftp_download(
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    prompter: State<'_, NativePrompter>,
    id: u32,
    transfer: u32,
    paths: Vec<String>,
    on_progress: Channel<Progress>,
) -> Result<Option<Downloaded>, String> {
    if paths.is_empty() || paths.iter().any(|path| !path.starts_with('/')) {
        return Err("Path di server tidak valid".to_owned());
    }
    let files = sessions.files(id)?;
    let transfer = files.begin(transfer)?;
    let prompter = prompter.for_window(&window);
    let Some(folder) = prompter.pick_download_folder().await else {
        return Ok(None);
    };
    // Gagal mengirim hanya kalau webview sudah ditutup.
    let report = |progress| drop(on_progress.send(progress));

    let work = async {
        report(Progress::Waiting);
        let _turn = files.turn.lock().await;
        report(Progress::Preparing);
        let started = Instant::now();
        // Channel sendiri, supaya isi folder lain tetap cepat dibuka. Server yang membatasi jumlah channel memakai yang
        // sudah ada.
        let sftp = match files.open().await {
            Ok(sftp) => Arc::new(sftp),
            Err(FilesError::Ssh(SshError::SftpRefused)) => files.browser().await?,
            Err(error) => return Err(error),
        };
        let plan = sftp.plan_download(&paths, &folder).await?;
        let existing = plan.existing().await;
        if !existing.is_empty() && !prompter.overwrite(&existing).await {
            return Ok(None);
        }
        let total = plan.bytes();
        report(Progress::Copying { done: 0, total });
        let sent = StdMutex::new(Instant::now());
        let summary = sftp
            .download(plan, !existing.is_empty(), &|done| {
                let mut sent = sent.lock().unwrap_or_else(PoisonError::into_inner);
                if sent.elapsed() >= PROGRESS_INTERVAL {
                    *sent = Instant::now();
                    report(Progress::Copying { done, total });
                }
            })
            .await?;
        Ok(Some((summary, started.elapsed())))
    };
    let result = transfer.run(work).await;

    let address = files.online.get().map_or("", |online| &online.address);
    let what = log_label(&paths);
    match result {
        Ok(Some((summary, elapsed))) => {
            log::info!(
                "{address}: unduh {what}: {} file, {} byte, {} ms, {} dilewati",
                summary.files,
                summary.bytes,
                elapsed.as_millis(),
                summary.skipped.len()
            );
            let skipped_count = summary.skipped.len();
            let mut skipped = summary.skipped;
            skipped.truncate(MAX_SKIPPED_SHOWN);
            Ok(Some(Downloaded {
                files: summary.files,
                bytes: summary.bytes,
                folder: folder.display().to_string(),
                skipped,
                skipped_count,
            }))
        }
        Ok(None) => {
            log::info!("{address}: unduh {what} dibatalkan");
            Ok(None)
        }
        Err(error) => {
            log::warn!(
                "{address}: unduh {what} gagal. {}",
                printable(&error.to_string())
            );
            Err(error.to_string())
        }
    }
}

#[tauri::command]
pub fn sftp_cancel(sessions: State<'_, Sessions>, id: u32, transfer: u32) {
    // Bisa saja sudah selesai, atau tab-nya sudah ditutup.
    if let Ok(files) = sessions.files(id) {
        files.cancel(transfer);
    }
}

fn log_label(paths: &[String]) -> String {
    match paths {
        [path] => printable(path),
        [first, rest @ ..] => format!("{} dan {} lainnya", printable(first), rest.len()),
        [] => String::new(),
    }
}

/// Nama file boleh berisi baris baru, yang bisa dipakai untuk memalsukan baris log.
fn printable(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn online() -> Files {
        let files = Files::default();
        let _ = files.online.set(Online {
            connection: Weak::new(),
            address: "dev@db".to_owned(),
            directory: None,
        });
        files
    }

    #[test]
    fn tilde_berarti_folder_home() {
        for (path, expected) in [
            ("~", "."),
            ("~/", "."),
            ("~/app", "app"),
            ("~//app", "app"),
            ("~lain/app", "~lain/app"),
            ("/srv/~", "/srv/~"),
        ] {
            assert_eq!(from_home(path), expected);
        }
    }

    #[test]
    fn nama_file_tidak_bisa_memalsukan_baris_log() {
        let paths = ["/a\n2026 INFO palsu\x1b[0m".to_owned(), "/b".to_owned()];
        assert_eq!(log_label(&paths), "/a?2026 INFO palsu?[0m dan 1 lainnya");
    }

    #[tokio::test]
    async fn sebelum_tersambung_dan_setelah_putus_ditolak() {
        let files = Files::default();
        assert!(files.begin(1).is_err());
        assert_eq!(
            files.list(None).await.unwrap_err().to_string(),
            NOT_CONNECTED
        );

        let files = online();
        assert!(files.begin(1).is_ok());
        files.close();
        assert!(files.begin(1).is_err());
    }

    #[tokio::test]
    async fn transfer_dibatalkan_user_atau_karena_koneksi_putus() {
        let files = online();
        let never = || std::future::pending::<Result<Option<()>, FilesError>>();

        let (first, second) = (files.begin(1).unwrap(), files.begin(2).unwrap());
        files.cancel(1);
        assert!(matches!(first.run(never()).await, Ok(None)));
        assert!(matches!(
            second.run(async { Ok(Some(())) }).await,
            Ok(Some(()))
        ));

        files.close();
        assert!(matches!(
            second.run(never()).await,
            Err(FilesError::Ssh(SshError::Disconnected))
        ));
        drop((first, second));
        assert!(files.transfers().is_empty());
    }

    #[test]
    fn jumlah_transfer_dibatasi() {
        let files = online();
        let running: Vec<_> = (0..)
            .map_while(|id| files.begin(id).ok())
            .take(MAX_TRANSFERS + 1)
            .collect();
        assert_eq!(running.len(), MAX_TRANSFERS);
        drop(running);
        assert!(files.begin(0).is_ok());
    }
}
