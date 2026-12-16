//! Panel file: melihat, mengunduh, mengunggah, dan mengelola file di server, lewat koneksi SSH tab itu.
//!
//! Webview hanya menyebut path di server. Path lokal selalu dari dialog native atau dari file yang dijatuhkan user, jadi
//! webview tidak bisa menentukan file lokal mana yang dibaca atau ditulis. Menimpa dan menghapus dikonfirmasi lewat dialog
//! native (ADR 0011).

use std::collections::HashMap;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{State, WebviewWindow};
use termul_core::Secret;
use termul_core::profile::{ProfileError, ProfileStore};
use termul_sftp::edit::{Synced, Uploaded};
use termul_sftp::ftp::{ConnectError, Ftp, FtpTarget};
use termul_sftp::paths::is_entry;
use termul_sftp::root::Password;
use termul_sftp::{Entry, Kind, Listing, Remote, Sftp, SftpError, Summary, UploadPlan, Version};
use termul_ssh::{Connection, SshError};
use tokio::sync::{Mutex, RwLock};
use tokio::task::spawn_blocking;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

use crate::local::Local;
use crate::prompts::{NativePrompter, printable};
use crate::ssh::Sessions;

const PROGRESS_INTERVAL: Duration = Duration::from_millis(200);
/// Transfer per tab, termasuk yang masih menunggu giliran.
const MAX_TRANSFERS: usize = 20;
/// Item yang dilewati dan disebut satu per satu ke UI.
const MAX_SKIPPED_SHOWN: usize = 100;
const NOT_CONNECTED: &str = "Tab belum tersambung";
pub const INVALID_PATH: &str = "Path di server tidak valid";
/// Edit sebagai root dan perintah lain yang butuh SSH.
pub fn not_for_ftp() -> FilesError {
    FilesError::Message("Hanya bisa untuk host SSH, tidak untuk FTP".to_owned())
}
/// Waktu untuk menghapus file sementara di server sebelum koneksinya ditutup.
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, thiserror::Error)]
pub enum FilesError {
    #[error("{NOT_CONNECTED}")]
    NotConnected,
    #[error(transparent)]
    Ssh(#[from] SshError),
    #[error(transparent)]
    Sftp(#[from] SftpError),
    #[error(transparent)]
    Ftp(#[from] ConnectError),
    /// Pesan untuk user, misalnya dari vault.
    #[error("{0}")]
    Message(String),
}

struct Online {
    link: Link,
    /// Untuk log.
    address: String,
    directory: Option<String>,
}

enum Link {
    /// Lemah: pemilik koneksi tetap task tab, dan panel file tidak boleh menahannya.
    Ssh(Weak<Connection>),
    /// Satu koneksi FTP hanya bisa satu transfer, jadi pekerjaan lain login lagi dengan password yang sama.
    Ftp(FtpLogin),
}

/// Untuk login ulang selama tab FTP terbuka (ADR 0018). Password-nya di-zero saat tab ditutup.
pub struct FtpLogin {
    pub target: FtpTarget,
    pub password: Secret,
    /// Sertifikat yang dipercaya user untuk server ini.
    pub known: Option<String>,
    /// Sertifikat koneksi pertama tab ini; koneksi berikutnya wajib sama.
    pub pinned: Option<String>,
}

impl FtpLogin {
    async fn connect(&self) -> Result<Ftp, FilesError> {
        let known = self.known.clone();
        Ok(Ftp::connect(&self.target, &self.password, known, self.pinned.clone()).await?)
    }
}

/// Panel file satu koneksi. Menyambung ulang membuat yang baru.
#[derive(Default)]
pub struct Files {
    online: OnceLock<Online>,
    /// Untuk melihat isi folder, dibuka saat pertama dibutuhkan.
    browser: Mutex<Option<Arc<Remote>>>,
    /// Satu transfer pada satu waktu. Yang lain menunggu sesuai urutan.
    turn: Mutex<()>,
    /// Dipegang selama file yang diedit dikirim. Tidak menunggu transfer lain, karena user baru saja menyimpannya.
    saving: RwLock<()>,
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
            link: Link::Ssh(Arc::downgrade(connection)),
            address,
            directory,
        });
    }

    /// Tab FTP. `first` adalah koneksi yang baru login, dipakai untuk melihat isi folder.
    pub async fn connected_ftp(
        &self,
        login: FtpLogin,
        first: Ftp,
        address: String,
        directory: Option<String>,
    ) {
        *self.browser.lock().await = Some(Arc::new(Remote::Ftp(Box::new(first))));
        let _ = self.online.set(Online {
            link: Link::Ftp(login),
            address,
            directory,
        });
    }

    /// Menghentikan semua pekerjaan. Dipanggil sebelum koneksinya ditutup.
    pub async fn close(&self) {
        self.closed.cancel();
        if let Some(browser) = self.browser.lock().await.take() {
            browser.close().await;
        }
        // Upload yang sedang berjalan memegang gilirannya sampai file sementaranya terhapus.
        let stopped = async {
            drop(self.turn.lock().await);
            drop(self.saving.write().await);
        };
        if timeout(CLEANUP_TIMEOUT, stopped).await.is_err() {
            log::warn!(
                "{}: upload belum berhenti saat koneksi ditutup",
                self.address()
            );
        }
    }

    pub fn is_online(&self, address: &str) -> bool {
        self.online().is_ok_and(|online| online.address == address)
    }

    /// Mengirim perubahan file yang sedang diedit. `progress` menerima jumlah byte yang sudah terkirim.
    pub async fn upload_edit(
        &self,
        synced: &mut Synced,
        local: &Path,
        remote: &str,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Uploaded, FilesError> {
        let _saving = self.saving.read().await;
        let server = self.until_closed(self.worker()).await?;
        // Tidak lewat `until_closed`: pembatalan harus sempat menghapus file sementara di server.
        match synced
            .upload(&server, local, remote, &self.closed, progress)
            .await
        {
            Err(SftpError::Cancelled) => Err(SshError::Disconnected.into()),
            result => Ok(result?),
        }
    }

    /// Koneksi tab ini, untuk menjalankan perintah seperti sudo.
    pub fn connection(&self) -> Result<Arc<Connection>, FilesError> {
        match &self.online()?.link {
            Link::Ssh(connection) => connection.upgrade().ok_or(FilesError::NotConnected),
            Link::Ftp(_) => Err(not_for_ftp()),
        }
    }

    /// Mengirim perubahan file root lewat sudo, dengan backup, hook validasi, dan rollback.
    pub async fn upload_edit_as_root(
        &self,
        synced: &mut Synced,
        local: &Path,
        remote: &str,
        hook: &str,
        password: Password,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Uploaded, FilesError> {
        let _saving = self.saving.read().await;
        let connection = self.connection()?;
        let sftp = self.until_closed(self.sftp_worker()).await?;
        let uploaded =
            synced.upload_as_root(&sftp, &connection, local, remote, hook, password, progress);
        self.until_closed(async { Ok(uploaded.await?) }).await
    }

    pub async fn version(&self, path: &str) -> Result<Option<Version>, FilesError> {
        let work = self.with_browser(|sftp| async move { Ok(sftp.version(path).await?) });
        self.until_closed(work).await
    }

    pub fn address(&self) -> &str {
        self.online.get().map_or("", |online| &online.address)
    }

    fn online(&self) -> Result<&Online, FilesError> {
        self.online
            .get()
            .filter(|_| !self.closed.is_cancelled())
            .ok_or(FilesError::NotConnected)
    }

    async fn open(&self) -> Result<Remote, FilesError> {
        match &self.online()?.link {
            Link::Ssh(connection) => {
                let connection = connection.upgrade().ok_or(FilesError::NotConnected)?;
                let sftp = Sftp::open(connection.open_sftp().await?).await?;
                Ok(Remote::Sftp(Arc::new(sftp)))
            }
            Link::Ftp(login) => Ok(Remote::Ftp(Box::new(login.connect().await?))),
        }
    }

    async fn browser(&self) -> Result<Arc<Remote>, FilesError> {
        let mut browser = self.browser.lock().await;
        if let Some(sftp) = &*browser {
            return Ok(Arc::clone(sftp));
        }
        let sftp = Arc::new(self.open().await?);
        *browser = Some(Arc::clone(&sftp));
        Ok(sftp)
    }

    /// Channel atau koneksi sendiri untuk pekerjaan yang lama, supaya isi folder lain tetap cepat dibuka. Server yang
    /// membatasi jumlahnya memakai yang sudah ada.
    pub async fn worker(&self) -> Result<Arc<Remote>, FilesError> {
        match self.open().await {
            Ok(remote) => Ok(Arc::new(remote)),
            Err(FilesError::Ssh(SshError::SftpRefused)) => self.browser().await,
            // Server FTP yang membatasi koneksi per alamat.
            Err(FilesError::Ftp(ConnectError::Refused { .. })) => self.browser().await,
            Err(error) => Err(error),
        }
    }

    /// Untuk edit sebagai root, yang hanya ada lewat SSH.
    pub async fn sftp_worker(&self) -> Result<Arc<Sftp>, FilesError> {
        let worker = self.worker().await?;
        worker.sftp().ok_or_else(not_for_ftp)
    }

    /// Server bisa menutup channel SFTP yang lama tidak dipakai, jadi dicoba sekali lagi dengan channel baru. `work` harus
    /// aman diulang.
    async fn with_browser<T, F: Future<Output = Result<T, FilesError>>>(
        &self,
        work: impl Fn(Arc<Remote>) -> F,
    ) -> Result<T, FilesError> {
        let sftp = self.browser().await?;
        match work(Arc::clone(&sftp)).await {
            Err(FilesError::Sftp(SftpError::Closed)) => {
                let mut browser = self.browser.lock().await;
                // Bisa sudah diganti permintaan lain.
                if browser.as_ref().is_some_and(|old| Arc::ptr_eq(old, &sftp)) {
                    *browser = None;
                }
                drop(browser);
                drop(sftp);
                work(self.browser().await?).await
            }
            result => result,
        }
    }

    pub async fn until_closed<T>(
        &self,
        work: impl Future<Output = Result<T, FilesError>>,
    ) -> Result<T, FilesError> {
        tokio::select! {
            biased;
            () = self.closed.cancelled() => Err(FilesError::NotConnected),
            result = work => result,
        }
    }

    /// Mencatat hasil sebuah pekerjaan. `what` sudah aman untuk log.
    fn finish<T>(
        &self,
        what: &str,
        result: Result<Option<T>, FilesError>,
        describe: impl FnOnce(&T) -> String,
    ) -> Result<Option<T>, String> {
        let address = self.address();
        match &result {
            Ok(Some(done)) => log::info!("{address}: {what}: {}", describe(done)),
            Ok(None) => log::info!("{address}: {what} dibatalkan"),
            Err(error) => {
                let reason = printable(&error.to_string());
                log::warn!("{address}: {what} gagal. {reason}");
            }
        }
        result.map_err(|error| error.to_string())
    }

    async fn list_with(&self, sftp: &Remote, path: Option<&str>) -> Result<Folder, FilesError> {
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

    pub fn begin(&self, id: u32) -> Result<Transfer<'_>, String> {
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
pub struct Transfer<'a> {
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
    pub async fn run<T>(
        &self,
        work: impl Future<Output = Result<Option<T>, FilesError>>,
    ) -> Result<Option<T>, FilesError> {
        tokio::select! {
            biased;
            () = self.cancelled.cancelled() => self.stopped(),
            result = work => result,
        }
    }

    /// Dibatalkan user, atau berhenti karena koneksinya berakhir.
    fn stopped<T>(&self) -> Result<Option<T>, FilesError> {
        if self.files.closed.is_cancelled() {
            Err(SshError::Disconnected.into())
        } else {
            Ok(None)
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

async fn read_folder(sftp: &Remote, path: &str) -> Result<Folder, SftpError> {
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
    let (panel, path) = (&files, path.as_deref());
    let work = files.with_browser(|sftp| async move { panel.list_with(&sftp, path).await });
    let result = files.until_closed(work).await;
    result.map_err(|error| error.to_string())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Progress {
    /// Sumber dan tujuannya sudah dipilih, dan transfer ini menunggu giliran.
    Waiting,
    /// Menghitung isi folder.
    Preparing,
    Copying {
        done: u64,
        total: u64,
    },
    Deleting {
        done: u64,
    },
}

/// Membatasi kiriman kemajuan ke UI: paling sering sekali per [`PROGRESS_INTERVAL`].
pub struct Throttle(StdMutex<Instant>);

impl Throttle {
    pub fn new() -> Self {
        Self(StdMutex::new(Instant::now()))
    }

    /// `true` kalau sudah boleh mengirim lagi.
    pub fn ready(&self) -> bool {
        let mut sent = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let ready = sent.elapsed() >= PROGRESS_INTERVAL;
        if ready {
            *sent = Instant::now();
        }
        ready
    }
}

/// Mengirim kemajuan ke UI, tetapi tidak lebih sering dari [`PROGRESS_INTERVAL`].
pub struct Reporter {
    channel: Channel<Progress>,
    throttle: Throttle,
}

impl Reporter {
    pub fn new(channel: Channel<Progress>) -> Self {
        let throttle = Throttle::new();
        Self { channel, throttle }
    }

    fn now(&self, progress: Progress) {
        // Gagal mengirim hanya kalau webview sudah ditutup.
        let _ = self.channel.send(progress);
    }

    pub fn sometimes(&self, progress: Progress) {
        if self.throttle.ready() {
            self.now(progress);
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Copied {
    files: usize,
    bytes: u64,
    folder: String,
    /// Yang tidak ikut; daftarnya bisa lebih pendek dari `skipped_count`.
    skipped: Vec<String>,
    skipped_count: usize,
}

impl Copied {
    fn new(summary: Summary, folder: String) -> Self {
        let skipped_count = summary.skipped.len();
        let mut skipped = summary.skipped;
        skipped.truncate(MAX_SKIPPED_SHOWN);
        Self {
            files: summary.files,
            bytes: summary.bytes,
            folder,
            skipped,
            skipped_count,
        }
    }
}

/// Mengunduh `paths` ke folder yang dipilih user. `None` kalau dibatalkan. `transfer` adalah nomor dari UI untuk
/// [`sftp_cancel`].
#[tauri::command]
#[allow(clippy::too_many_arguments)] // Nama argumennya bagian dari IPC.
pub async fn sftp_download(
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    prompter: State<'_, NativePrompter>,
    local: State<'_, Arc<Local>>,
    id: u32,
    transfer: u32,
    paths: Vec<String>,
    target: Option<String>,
    on_progress: Channel<Progress>,
) -> Result<Option<Copied>, String> {
    if paths.is_empty() || paths.iter().any(|path| !path.starts_with('/')) {
        return Err(INVALID_PATH.to_owned());
    }
    let files = sessions.files(id)?;
    let transfer = files.begin(transfer)?;
    let prompter = prompter.for_window(&window);
    // Ke folder yang sedang dibuka di panel PC, atau yang dipilih lewat dialog.
    let folder = match target {
        Some(target) => local.folder(&target)?,
        None => match prompter.pick_download_folder().await {
            Some(folder) if local.is_protected(&folder) => {
                return Err(format!(
                    "Dilindungi TermUL, jadi tidak dipakai: {}",
                    folder.display()
                ));
            }
            Some(folder) => folder,
            None => return Ok(None),
        },
    };
    let reporter = Reporter::new(on_progress);

    let work = async {
        reporter.now(Progress::Waiting);
        let _turn = files.turn.lock().await;
        reporter.now(Progress::Preparing);
        let started = Instant::now();
        let sftp = files.worker().await?;
        let plan = sftp.plan_download(&paths, &folder).await?;
        let existing = plan.existing().await;
        if !existing.is_empty() {
            let names = existing.iter().filter_map(|path| path.file_name());
            let names = names.map(|name| name.to_string_lossy().into_owned());
            let names: Vec<_> = names.collect();
            if !prompter.overwrite("folder tujuan", &names).await {
                return Ok(None);
            }
        }
        let total = plan.bytes();
        reporter.now(Progress::Copying { done: 0, total });
        let report = |done| reporter.sometimes(Progress::Copying { done, total });
        let summary = sftp.download(plan, !existing.is_empty(), &report).await?;
        Ok(Some((summary, started.elapsed())))
    };
    let result = transfer.run(work).await;
    let copied = files.finish(&format!("unduh {}", log_label(&paths)), result, describe)?;
    Ok(copied.map(|(summary, _)| Copied::new(summary, folder.display().to_string())))
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UploadSource {
    /// Dipilih user lewat dialog.
    Files,
    Folder,
    /// Dijatuhkan user ke window; lihat [`Dropped`].
    Dropped {
        token: u32,
    },
    /// Dari panel PC. Path-nya dari webview, jadi folder yang dilindungi ditolak (ADR 0014).
    Local {
        paths: Vec<String>,
    },
}

/// File yang terakhir dijatuhkan user ke window. Webview hanya menerima nomornya, jadi tidak bisa menyebut file lokal
/// pilihannya sendiri untuk diunggah.
#[derive(Default)]
pub struct Dropped(StdMutex<(u32, Vec<PathBuf>)>);

impl Dropped {
    pub fn keep(&self, paths: Vec<PathBuf>) -> u32 {
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *last = (last.0.wrapping_add(1), paths);
        last.0
    }

    /// Hanya bisa diambil sekali.
    fn take(&self, token: u32) -> Vec<PathBuf> {
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if last.0 == token {
            mem::take(&mut last.1)
        } else {
            Vec::new()
        }
    }
}

/// Mengunggah file atau folder lokal ke folder `directory` di server. `None` kalau dibatalkan.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // Nama argumennya bagian dari IPC.
pub async fn sftp_upload(
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    prompter: State<'_, NativePrompter>,
    dropped: State<'_, Dropped>,
    local: State<'_, Arc<Local>>,
    id: u32,
    transfer: u32,
    directory: String,
    source: UploadSource,
    on_progress: Channel<Progress>,
) -> Result<Option<Copied>, String> {
    if !directory.starts_with('/') {
        return Err(INVALID_PATH.to_owned());
    }
    let files = sessions.files(id)?;
    let transfer = files.begin(transfer)?;
    let prompter = prompter.for_window(&window);
    let sources = match source {
        UploadSource::Files => prompter.pick_upload_files().await,
        UploadSource::Folder => prompter.pick_upload_folder().await.into_iter().collect(),
        UploadSource::Dropped { token } => dropped.take(token),
        UploadSource::Local { paths } => {
            let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
            if paths.iter().any(|path| !path.is_absolute()) {
                return Err("Path di PC tidak valid".to_owned());
            }
            paths
        }
    };
    if sources.is_empty() {
        return Ok(None);
    }
    let what = format!("unggah {} item ke {}", sources.len(), printable(&directory));
    let reporter = Reporter::new(on_progress);

    let prepare = async {
        reporter.now(Progress::Waiting);
        let turn = files.turn.lock().await;
        reporter.now(Progress::Preparing);
        let started = Instant::now();
        let plan = UploadPlan::read(sources, directory.clone(), local.protected()).await?;
        let sftp = files.worker().await?;
        let existing = sftp.existing(&plan).await?;
        if !existing.is_empty() && !prompter.overwrite(files.address(), &existing).await {
            return Ok(None);
        }
        Ok(Some((turn, sftp, plan, !existing.is_empty(), started)))
    };
    let result = match transfer.run(prepare).await {
        Ok(Some((_turn, sftp, plan, overwrite, started))) => {
            let total = plan.bytes();
            reporter.now(Progress::Copying { done: 0, total });
            let report = |done| reporter.sometimes(Progress::Copying { done, total });
            // Tidak lewat `run`: pembatalan harus sempat menghapus file sementara di server.
            let uploaded = sftp.upload(plan, overwrite, &transfer.cancelled, &report);
            match uploaded.await {
                Ok(summary) => Ok(Some((summary, started.elapsed()))),
                Err(SftpError::Cancelled) => transfer.stopped(),
                Err(error) => Err(error.into()),
            }
        }
        Ok(None) => Ok(None),
        Err(error) => Err(error),
    };
    let copied = files.finish(&what, result, describe)?;
    Ok(copied.map(|(summary, _)| Copied::new(summary, directory)))
}

/// Menyalin `paths` dari tab `id` langsung ke folder `directory` di tab `target`, tanpa salinan di PC, seperti "Upload ke"
/// di versi Java. User menyetujuinya dulu di dialog native. Transfernya terdaftar di tab `id`, tempat user memintanya, dan
/// berhenti kalau salah satu tab ditutup. `None` kalau dibatalkan.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // Nama argumennya bagian dari IPC.
pub async fn sftp_copy(
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    prompter: State<'_, NativePrompter>,
    profiles: State<'_, Arc<ProfileStore>>,
    id: u32,
    transfer: u32,
    paths: Vec<String>,
    target: u32,
    directory: String,
    on_progress: Channel<Progress>,
) -> Result<Option<Copied>, String> {
    let valid = !paths.is_empty() && paths.iter().all(|path| path.starts_with('/'));
    if !valid || !directory.starts_with('/') || target == id {
        return Err(INVALID_PATH.to_owned());
    }
    let (source, destination) = (sessions.files(id)?, sessions.files(target)?);
    let (Some(from), Some(to)) = (sessions.host_of(id)?, sessions.host_of(target)?) else {
        return Err(NOT_CONNECTED.to_owned());
    };
    let profiles = Arc::clone(&profiles);
    let hosts = spawn_blocking(move || {
        let profiles = profiles.load_with_temporary()?;
        let (from, to) = (profiles.get(from)?, profiles.get(to)?);
        Ok::<_, ProfileError>((from.name.clone(), to.name.clone(), to.needs_guard()))
    });
    let (from, to, sensitive) = hosts
        .await
        .map_err(|_| "Daftar host gagal dibaca")?
        .map_err(|error| error.to_string())?;
    let transfer = source.begin(transfer)?;
    let prompter = prompter.for_window(&window);
    let place = destination.address();
    if !prompter
        .copy_between(&from, &paths, &to, place, &directory, sensitive)
        .await
    {
        return Ok(None);
    }
    // Path yang sama di server yang sama adalah file yang sama.
    let same_server = source.address() == place;
    let what = format!(
        "salin {} ke {place} {}",
        log_label(&paths),
        printable(&directory)
    );
    let reporter = Reporter::new(on_progress);

    let prepare = async {
        reporter.now(Progress::Waiting);
        // Giliran tab tujuan, karena di sanalah file ditulis.
        let turn = destination.turn.lock().await;
        reporter.now(Progress::Preparing);
        let started = Instant::now();
        let (reader, writer) = (source.worker().await?, destination.worker().await?);
        let plan = reader.plan_copy(&paths, &directory, same_server).await?;
        let existing = writer.existing_paths(plan.roots()).await?;
        if !existing.is_empty() && !prompter.overwrite(place, &existing).await {
            return Ok(None);
        }
        Ok(Some((
            turn,
            reader,
            writer,
            plan,
            !existing.is_empty(),
            started,
        )))
    };
    let work = async {
        match transfer.run(prepare).await {
            Ok(Some((_turn, reader, writer, plan, overwrite, started))) => {
                let total = plan.bytes();
                reporter.now(Progress::Copying { done: 0, total });
                let report = |done| reporter.sometimes(Progress::Copying { done, total });
                // Tidak lewat `run`: pembatalan harus sempat menghapus file sementara di server tujuan.
                let copied =
                    writer.copy_from(&reader, plan, overwrite, &transfer.cancelled, &report);
                match copied.await {
                    Ok(summary) => Ok(Some((summary, started.elapsed()))),
                    Err(SftpError::Cancelled) => transfer.stopped(),
                    Err(error) => Err(error.into()),
                }
            }
            Ok(None) => Ok(None),
            Err(error) => Err(error),
        }
    };
    let mut result = stopping_with(work, &destination, &transfer.cancelled).await;
    if matches!(result, Ok(None)) && destination.closed.is_cancelled() {
        result = Err(FilesError::Message("Tab tujuan sudah ditutup".to_owned()));
    }
    let copied = source.finish(&what, result, describe)?;
    Ok(copied.map(|(summary, _)| Copied::new(summary, directory)))
}

/// Menunggu `work` sampai selesai. Kalau tab `other` ditutup lebih dulu, `cancelled` dibatalkan dan `work` tetap ditunggu,
/// supaya file sementaranya sempat dihapus.
async fn stopping_with<T>(
    work: impl Future<Output = T>,
    other: &Files,
    cancelled: &CancellationToken,
) -> T {
    tokio::pin!(work);
    tokio::select! {
        biased;
        result = &mut work => result,
        () = other.closed.cancelled() => {
            cancelled.cancel();
            work.await
        }
    }
}

/// Menghapus `paths` beserta isinya setelah user menyetujuinya di dialog native. Hasilnya jumlah yang dihapus, atau `None`
/// kalau dibatalkan. Tidak menunggu giliran transfer.
#[tauri::command]
pub async fn sftp_delete(
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    prompter: State<'_, NativePrompter>,
    id: u32,
    transfer: u32,
    paths: Vec<String>,
    on_progress: Channel<Progress>,
) -> Result<Option<u64>, String> {
    if paths.is_empty() || !paths.iter().all(|path| is_entry(path)) {
        return Err(INVALID_PATH.to_owned());
    }
    let files = sessions.files(id)?;
    let transfer = files.begin(transfer)?;
    let prompter = prompter.for_window(&window);
    let reporter = Reporter::new(on_progress);
    let work = async {
        if !prompter.delete_files(files.address(), &paths).await {
            return Ok(None);
        }
        reporter.now(Progress::Deleting { done: 0 });
        let sftp = files.worker().await?;
        let report = |done| reporter.sometimes(Progress::Deleting { done });
        Ok(Some(sftp.delete(&paths, &report).await?))
    };
    let result = transfer.run(work).await;
    let what = format!("hapus {}", log_label(&paths));
    files.finish(&what, result, |count| format!("{count} item"))
}

/// Perubahan singkat, yang tidak menghapus atau menimpa apa pun.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Change {
    MakeDirectory { directory: String, name: String },
    Rename { path: String, name: String },
    SetMode { paths: Vec<String>, mode: u32 },
}

impl Change {
    async fn apply(&self, sftp: &Remote) -> Result<(), SftpError> {
        match self {
            Self::MakeDirectory { directory, name } => sftp.make_directory(directory, name).await,
            Self::Rename { path, name } => sftp.rename(path, name).await,
            Self::SetMode { paths, mode } => {
                for path in paths {
                    sftp.set_mode(path, *mode).await?;
                }
                Ok(())
            }
        }
    }

    fn log_label(&self) -> String {
        match self {
            Self::MakeDirectory { directory, name } => {
                format!(
                    "buat folder {} di {}",
                    printable(name),
                    printable(directory)
                )
            }
            Self::Rename { path, name } => {
                format!("ganti nama {} menjadi {}", printable(path), printable(name))
            }
            Self::SetMode { paths, mode } => {
                format!("ubah izin {} menjadi {mode:04o}", log_label(paths))
            }
        }
    }
}

#[tauri::command]
pub async fn sftp_change(
    sessions: State<'_, Sessions>,
    id: u32,
    change: Change,
) -> Result<(), String> {
    let files = sessions.files(id)?;
    let change = &change;
    let work = files.with_browser(|sftp| async move { Ok(change.apply(&sftp).await?) });
    let result = files.until_closed(work).await;
    let done = files.finish(&change.log_label(), result.map(Some), |()| {
        "selesai".to_owned()
    });
    done.map(drop)
}

#[tauri::command]
pub fn sftp_cancel(sessions: State<'_, Sessions>, id: u32, transfer: u32) {
    // Bisa saja sudah selesai, atau tab-nya sudah ditutup.
    if let Ok(files) = sessions.files(id) {
        files.cancel(transfer);
    }
}

fn describe((summary, elapsed): &(Summary, Duration)) -> String {
    format!(
        "{} file, {} byte, {} ms, {} dilewati",
        summary.files,
        summary.bytes,
        elapsed.as_millis(),
        summary.skipped.len()
    )
}

fn log_label(paths: &[String]) -> String {
    match paths {
        [path] => printable(path),
        [first, rest @ ..] => format!("{} dan {} lainnya", printable(first), rest.len()),
        [] => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use tokio::sync::Notify;

    use super::*;

    fn online() -> Files {
        let files = Files::default();
        let _ = files.online.set(Online {
            link: Link::Ssh(Weak::new()),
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
            files.open().await.map(drop).unwrap_err().to_string(),
            NOT_CONNECTED
        );

        let files = online();
        assert!(files.begin(1).is_ok());
        files.close().await;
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

        files.close().await;
        assert!(matches!(
            second.run(never()).await,
            Err(FilesError::Ssh(SshError::Disconnected))
        ));
        drop((first, second));
        assert!(files.transfers().is_empty());
    }

    #[tokio::test]
    async fn menutup_tab_menunggu_upload_membersihkan_server() {
        let files = Arc::new(online());
        let (cleaned, started) = (Arc::new(AtomicBool::new(false)), Arc::new(Notify::new()));
        let upload = {
            let (files, cleaned) = (Arc::clone(&files), Arc::clone(&cleaned));
            let started = Arc::clone(&started);
            async move {
                let _turn = files.turn.lock().await;
                started.notify_one();
                files.closed.cancelled().await;
                tokio::time::sleep(Duration::from_millis(50)).await;
                cleaned.store(true, Ordering::Relaxed);
            }
        };
        let upload = tokio::spawn(upload);
        started.notified().await;
        files.close().await;
        assert!(cleaned.load(Ordering::Relaxed));
        upload.await.unwrap();
    }

    #[test]
    fn file_yang_dijatuhkan_hanya_bisa_dipakai_sekali() {
        let dropped = Dropped::default();
        let first = dropped.keep(vec!["a".into()]);
        let second = dropped.keep(vec!["b".into()]);
        assert!(dropped.take(first).is_empty());
        assert_eq!(dropped.take(second), [PathBuf::from("b")]);
        assert!(dropped.take(second).is_empty());
        assert!(dropped.take(0).is_empty());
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
