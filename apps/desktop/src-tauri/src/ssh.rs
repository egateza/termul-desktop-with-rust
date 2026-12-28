//! Tab SSH. Satu task per tab memegang koneksi dan shell-nya; tab yang ditutup menghentikan task itu. Tab terminal lokal
//! (`local_term.rs`) memakai daftar tab dan command input, ukuran, konfirmasi output, dan tutup yang sama.
//!
//! Akhir sesi ditampilkan UI sebagai notifikasi singkat dan detailnya masuk log. Di terminal hanya ada output server.

use std::collections::{HashMap, HashSet};
use std::env;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use log::Level;
use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{State, WebviewWindow};
use termul_core::Secret;
use termul_core::profile::{self, HostProfile, ProfileError, ProfileStore, Profiles};
use termul_sftp::ftp::KnownCerts;
use termul_ssh::host_key::HostKeyRejection;
use termul_ssh::{
    AuthMethod, Connection, KnownHosts, PtySize, ShellEvent, ShellInput, ShellOutput, SshError,
    Target, connect,
};
use tokio::sync::{Semaphore, mpsc, oneshot};
use tokio::task::{AbortHandle, spawn_blocking};
use tokio::time::{Instant, timeout_at};
use uuid::Uuid;

use crate::edits::Edits;
use crate::ftp::{self, FtpEnd, FtpHost};
use crate::prompts::NativePrompter;
use crate::sftp::Files;
use crate::texts;
use crate::vault::{Found, InjectChoice, SecretKind, Vault, VaultPrompter, label};

/// Byte yang boleh dikirim tanpa konfirmasi UI. Harus jauh di atas `ACK_EVERY` di TerminalView.tsx.
const MAX_IN_FLIGHT: usize = 512 * 1024;
/// Server mengirim banyak paket kecil, dan satu IPC per paket jauh lebih mahal daripada isinya.
const MAX_BATCH: usize = 64 * 1024;
const FLUSH_INTERVAL: Duration = Duration::from_millis(8);
const MAX_QUEUED_INPUT: usize = 256;
const MAX_TABS: usize = 32;
const MAX_PTY_SIDE: u32 = 2000;

/// Mengembalikan mode yang bisa ditinggalkan program seperti `vim` saat koneksi putus: layar alternatif, mouse, bracketed
/// paste, lalu soft reset. Sengaja `?1047`, karena `?1049` juga memindahkan kursor.
const RESET_MODES: &[u8] = b"\x1b[?1047l\x1b[?1000;1002;1003;1004;1006;2004l\x1b[!p\r\n";

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TabState {
    Connected,
    /// `lost` = sesi yang sudah tersambung putus karena koneksinya, bukan karena `exit` atau tab ditutup. UI lalu
    /// menyambung ulang sendiri, seperti versi Java.
    Ended {
        notice: Notice,
        lost: bool,
    },
    /// OS server baru terdeteksi atau berubah, dan sudah tersimpan di profil.
    Os,
}

/// Koneksi yang sudah tersambung putus di tengah jalan. Shell yang keluar memberi exit code, sedangkan tab yang ditutup
/// atau disambung ulang manual berakhir tanpa error.
fn connection_lost(connected: bool, result: &Result<Option<u32>, SshError>) -> bool {
    connected
        && matches!(result, Err(error) if !matches!(error, SshError::Cancelled | SshError::ShellRefused))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Notice {
    message: String,
    severity: Severity,
}

impl Notice {
    pub(crate) fn info(message: String) -> Self {
        Self {
            message,
            severity: Severity::Info,
        }
    }

    pub(crate) fn error(message: String) -> Self {
        Self {
            message,
            severity: Severity::Error,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    /// Sesi berakhir biasa atau dibatalkan user.
    Info,
    Error,
    /// Peringatan keamanan: notifikasinya tidak boleh hilang sendiri.
    Security,
}

/// Cara sebuah sesi berakhir.
#[derive(Debug, PartialEq)]
struct Ending {
    /// Untuk log.
    detail: String,
    notice: Notice,
}

impl Ending {
    /// `result` berisi exit code shell kalau ada.
    fn new(address: &str, result: Result<Option<u32>, SshError>) -> Self {
        let (severity, message, detail) = match result {
            Ok(None) => (Severity::Info, "Koneksi ditutup".to_owned(), None),
            Ok(Some(code)) => (Severity::Info, format!("Shell selesai ({code})"), None),
            Err(error) => {
                let severity = match error {
                    SshError::Cancelled => Severity::Info,
                    SshError::HostKey(
                        HostKeyRejection::Changed { .. } | HostKeyRejection::Revoked(_),
                    ) => Severity::Security,
                    _ => Severity::Error,
                };
                (severity, summary(&error), Some(error.to_string()))
            }
        };
        Self {
            detail: format!("{address}: {}", detail.as_ref().unwrap_or(&message)),
            notice: Notice { message, severity },
        }
    }

    fn ftp(address: &str, result: Result<(), FtpEnd>) -> Self {
        match result {
            Ok(()) => Self::new(address, Ok(None)),
            Err(FtpEnd::Cancelled) => Self::new(address, Err(SshError::Cancelled)),
            Err(error) => {
                let message = error.to_string();
                let severity = if error.is_security() {
                    Severity::Security
                } else {
                    Severity::Error
                };
                Self {
                    detail: format!("{address}: {message}"),
                    notice: Notice { message, severity },
                }
            }
        }
    }

    fn failed(message: String) -> Self {
        Self {
            detail: message.clone(),
            notice: Notice::error(message),
        }
    }

    fn level(&self) -> Level {
        match self.notice.severity {
            Severity::Info => Level::Info,
            Severity::Error | Severity::Security => Level::Warn,
        }
    }
}

/// Pesan untuk UI. Alasan dari OS terlalu teknis, dan cukup ada di log.
pub fn summary(error: &SshError) -> String {
    match error {
        SshError::Unreachable { address, .. } => format!("Tidak bisa tersambung ke {address}"),
        error => error.to_string(),
    }
}

/// Tujuan dan folder awal dari daftar host. Webview hanya menyebut id-nya.
pub fn resolve(profiles: &Profiles, host: Uuid) -> Result<(Target, Option<String>), ProfileError> {
    let route = profiles.route(host)?;
    if route[0].protocol.is_ftp() {
        return Err(ProfileError::NotSsh);
    }
    let directory = route[0].initial_directory.clone();
    let mut jump = None;
    for profile in route[1..].iter().rev() {
        jump = Some(Box::new(to_target(profile, jump)?));
    }
    Ok((to_target(route[0], jump)?, directory))
}

fn to_target(profile: &HostProfile, jump: Option<Box<Target>>) -> Result<Target, ProfileError> {
    let auth = match (profile.auth_method, &profile.private_key_path) {
        (profile::AuthMethod::Key, Some(path)) => AuthMethod::Key(expand_home(path)),
        (profile::AuthMethod::Key, None) => return Err(ProfileError::Missing("File private key")),
        (profile::AuthMethod::Agent, _) => AuthMethod::DefaultKeys,
        (profile::AuthMethod::Password, _) => AuthMethod::Password,
    };
    Ok(Target {
        profile: profile.id,
        host: profile.host.clone(),
        port: profile.port,
        username: profile.username.clone(),
        auth,
        jump,
    })
}

fn expand_home(path: &str) -> PathBuf {
    let relative = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\"));
    match (relative, env::home_dir()) {
        (Some(relative), Some(home)) => home.join(relative),
        _ => path.into(),
    }
}

/// Kutip tunggal POSIX, supaya isi path tidak pernah dibaca sebagai perintah.
fn change_directory(path: &str) -> Vec<u8> {
    format!("cd '{}'\r", path.replace('\'', r"'\''")).into_bytes()
}

pub(crate) enum Input {
    Data(Vec<u8>),
    Secret(Secret),
    Resize(PtySize),
}

/// Output ke satu terminal, dengan backpressure: pengirim menunggu saat UI tertinggal.
pub(crate) struct Screen {
    output: Channel<InvokeResponseBody>,
    credit: Semaphore,
}

impl Screen {
    pub(crate) fn new(output: Channel<InvokeResponseBody>) -> Self {
        Self {
            output,
            credit: Semaphore::new(MAX_IN_FLIGHT),
        }
    }

    pub(crate) async fn print(&self, bytes: Vec<u8>) {
        let size = u32::try_from(bytes.len().min(MAX_IN_FLIGHT)).unwrap_or(u32::MAX);
        if let Ok(credit) = self.credit.acquire_many(size).await {
            credit.forget(); // Dikembalikan oleh ack.
            // Gagal hanya kalau webview sudah ditutup.
            let _ = self.output.send(InvokeResponseBody::Raw(bytes));
        }
    }

    fn ack(&self, bytes: usize) {
        let in_flight = MAX_IN_FLIGHT.saturating_sub(self.credit.available_permits());
        self.credit.add_permits(bytes.min(in_flight));
    }
}

struct Tab {
    /// Profil host tab SSH; `None` untuk terminal lokal.
    host: Option<Uuid>,
    /// Shell sedang terbuka.
    connected: Arc<AtomicBool>,
    input: mpsc::Sender<Input>,
    /// Task tab berhenti saat sender ini di-drop. Terpisah dari `input`, karena task yang sedang menunggu server menerima
    /// input tidak membaca antreannya.
    _open: oneshot::Sender<()>,
    screen: Arc<Screen>,
    files: Arc<Files>,
}

pub struct Sessions {
    tabs: Mutex<HashMap<u32, Tab>>,
    certs: Arc<KnownCerts>,
    /// Profil yang OS-nya sudah dideteksi selama aplikasi berjalan, seperti versi Java: sekali per profil.
    detected: Arc<Mutex<HashSet<Uuid>>>,
    profiles: Arc<ProfileStore>,
    known_hosts: Arc<KnownHosts>,
    vault: Arc<Vault>,
}

impl Sessions {
    pub fn new(
        profiles: Arc<ProfileStore>,
        known_hosts: Arc<KnownHosts>,
        certs: Arc<KnownCerts>,
        vault: Arc<Vault>,
    ) -> Self {
        Self {
            tabs: Mutex::default(),
            certs,
            detected: Arc::default(),
            profiles,
            known_hosts,
            vault,
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<u32, Tab>> {
        lock(&self.tabs)
    }

    pub fn files(&self, id: u32) -> Result<Arc<Files>, String> {
        Ok(self.tab(id)?.1)
    }

    /// Profil host tab ini, atau `None` untuk terminal lokal.
    pub fn host_of(&self, id: u32) -> Result<Option<Uuid>, String> {
        let tabs = self.lock();
        Ok(tabs.get(&id).ok_or("Tab tidak ditemukan")?.host)
    }

    pub fn tab(&self, id: u32) -> Result<(Uuid, Arc<Files>), String> {
        let tabs = self.lock();
        let tab = tabs.get(&id).ok_or("Tab tidak ditemukan")?;
        let host = tab.host.ok_or("Panel file hanya untuk tab SSH")?;
        Ok((host, Arc::clone(&tab.files)))
    }

    /// Memasang tab baru, atau mengganti tab dengan id yang sama (sambung ulang). Task tab membaca `Opened`.
    pub(crate) fn open_tab(
        &self,
        id: u32,
        host: Option<Uuid>,
        output: Channel<InvokeResponseBody>,
    ) -> Result<Opened, String> {
        let (sender, input) = mpsc::channel(MAX_QUEUED_INPUT);
        let (open, closed) = oneshot::channel();
        let connected = Arc::new(AtomicBool::new(false));
        let screen = Arc::new(Screen::new(output));
        let files = Arc::new(Files::default());
        let mut tabs = self.lock();
        if tabs.len() >= MAX_TABS && !tabs.contains_key(&id) {
            return Err(format!("Paling banyak {MAX_TABS} tab"));
        }
        let tab = Tab {
            host,
            connected: Arc::clone(&connected),
            input: sender,
            _open: open,
            screen: Arc::clone(&screen),
            files: Arc::clone(&files),
        };
        if let Some(previous) = tabs.insert(id, tab) {
            previous.screen.credit.close();
        }
        Ok(Opened {
            input,
            closed,
            connected,
            screen,
            files,
        })
    }

    /// Tab mana pun yang sedang tersambung ke `address` lewat profil `host`.
    pub fn online(&self, host: Uuid, address: &str) -> Option<Arc<Files>> {
        let tabs = self.lock();
        let online = tabs
            .values()
            .find(|tab| tab.host == Some(host) && tab.files.is_online(address));
        online.map(|tab| Arc::clone(&tab.files))
    }

    /// Teks yang diketik untuk user, misalnya snippet. Tidak dikirim kalau tab belum tersambung.
    pub fn type_text(&self, id: u32, text: String) -> Result<(), String> {
        let connected = {
            let tabs = self.lock();
            let tab = tabs.get(&id).ok_or("Tab tidak ditemukan")?;
            tab.connected.load(Ordering::Relaxed)
        };
        if !connected {
            return Err("Tidak dikirim karena tab belum tersambung".to_owned());
        }
        self.send(id, Input::Data(text.into_bytes()))
    }

    fn send(&self, id: u32, input: Input) -> Result<(), String> {
        let tabs = self.lock();
        let tab = tabs.get(&id).ok_or("Tab tidak ditemukan")?;
        match tab.input.try_send(input) {
            // Tertutup berarti koneksinya sudah berakhir, dan UI sudah menyebutkannya.
            Ok(()) | Err(mpsc::error::TrySendError::Closed(_)) => Ok(()),
            Err(mpsc::error::TrySendError::Full(_)) => {
                Err("Server belum menerima input sebelumnya".to_owned())
            }
        }
    }
}

/// Bagian tab yang dipegang task-nya.
pub(crate) struct Opened {
    pub(crate) input: mpsc::Receiver<Input>,
    /// Selesai saat tab ditutup atau diganti.
    pub(crate) closed: oneshot::Receiver<()>,
    /// Shell sedang terbuka.
    pub(crate) connected: Arc<AtomicBool>,
    pub(crate) screen: Arc<Screen>,
    files: Arc<Files>,
}

/// Akhir task tab: mode terminal yang mungkin ditinggalkan program dikembalikan, lalu UI diberi tahu.
pub(crate) async fn end_tab(
    connected: &AtomicBool,
    screen: &Screen,
    state: &Channel<TabState>,
    notice: Notice,
    lost: bool,
) {
    if connected.swap(false, Ordering::Relaxed) {
        screen.print(RESET_MODES.to_vec()).await;
    }
    // Gagal hanya kalau webview sudah ditutup.
    let _ = state.send(TabState::Ended { notice, lost });
}

pub(crate) fn pty_size(columns: u32, rows: u32) -> PtySize {
    PtySize {
        columns: columns.clamp(1, MAX_PTY_SIDE),
        rows: rows.clamp(1, MAX_PTY_SIDE),
    }
}

/// Membuka koneksi untuk sebuah tab. Dipanggil lagi dengan id yang sama untuk menyambung ulang. `files_only` membuka
/// koneksi untuk panel file saja, tanpa shell, seperti "Buka SFTP saja" di versi Java.
#[tauri::command]
#[expect(clippy::too_many_arguments, reason = "argumen command Tauri")]
pub fn ssh_open(
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    prompter: State<'_, NativePrompter>,
    id: u32,
    host: Uuid,
    columns: u32,
    rows: u32,
    files_only: bool,
    on_output: Channel<InvokeResponseBody>,
    on_state: Channel<TabState>,
) -> Result<(), String> {
    let Opened {
        input: receiver,
        closed,
        connected,
        screen,
        files,
    } = sessions.open_tab(id, Some(host), on_output)?;
    let profiles = Arc::clone(&sessions.profiles);
    let used = Arc::clone(&sessions.profiles);
    let detected = Arc::clone(&sessions.detected);
    let known_hosts = Arc::clone(&sessions.known_hosts);
    let certs = Arc::clone(&sessions.certs);
    let prompter = VaultPrompter {
        vault: Arc::clone(&sessions.vault),
        manual: prompter.for_window(&window),
    };
    tauri::async_runtime::spawn(async move {
        let loaded = spawn_blocking(move || {
            let profiles = profiles.load_with_temporary()?;
            let profile = profiles.get(host)?;
            if profile.protocol.is_ftp() {
                return Ok(Opening::Ftp(FtpHost::of(profile)));
            }
            resolve(&profiles, host).map(|(target, directory)| Opening::Ssh(target, directory))
        });
        let mut lost = false;
        let ending = match loaded.await {
            Ok(Ok(Opening::Ftp(ftp_host))) => {
                let address = ftp_host.target.address();
                let started = || {
                    connected.store(true, Ordering::Relaxed);
                    let _ = on_state.send(TabState::Connected);
                    mark_used(&used, host);
                };
                let result = ftp::run(
                    ftp_host, &files, &certs, &prompter, receiver, closed, started,
                )
                .await;
                Ending::ftp(&address, result)
            }
            Ok(Ok(Opening::Ssh(target, directory))) => {
                let address = target.address();
                let session = Session {
                    target,
                    directory,
                    size: pty_size(columns, rows),
                    files_only,
                    connected: &connected,
                    state: &on_state,
                    screen: &screen,
                    profiles: used,
                    detected,
                    files: &files,
                };
                let result = session.run(receiver, closed, &known_hosts, &prompter).await;
                lost = connection_lost(connected.load(Ordering::Relaxed), &result);
                Ending::new(&address, result)
            }
            Ok(Err(error)) => Ending::failed(error.to_string()),
            Err(_) => Ending::failed("Daftar host gagal dibaca".to_owned()),
        };
        log::log!(ending.level(), "{}", ending.detail);
        end_tab(&connected, &screen, &on_state, ending.notice, lost).await;
    });
    Ok(())
}

/// Untuk daftar "Terakhir dipakai". Tidak ditunggu, dan kegagalannya tidak mengganggu sesi.
fn mark_used(profiles: &Arc<ProfileStore>, id: Uuid) {
    // Profil sementara tidak meninggalkan jejak di daftar host.
    if profiles.is_temporary(id) {
        return;
    }
    let profiles = Arc::clone(profiles);
    spawn_blocking(move || {
        let marked = profiles.update(|profiles| {
            profiles.mark_used(id);
            Ok(())
        });
        if let Err(error) = marked {
            log::warn!("Daftar terakhir dipakai gagal disimpan. {error}");
        }
    });
}

enum Opening {
    Ssh(Target, Option<String>),
    Ftp(FtpHost),
}

/// Menghentikan deteksi OS saat sesinya selesai, termasuk saat berhenti karena error.
struct Detection(AbortHandle);

impl Drop for Detection {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

// Command sinkron dijalankan berurutan, jadi urutan ketikan terjaga.
#[tauri::command]
pub fn ssh_input(sessions: State<'_, Sessions>, id: u32, data: String) -> Result<(), String> {
    sessions.send(id, Input::Data(data.into_bytes()))
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InjectKind {
    Login,
    Sudo,
    Root,
}

impl From<InjectKind> for SecretKind {
    fn from(kind: InjectKind) -> Self {
        match kind {
            InjectKind::Login => Self::Login,
            InjectKind::Sudo => Self::Sudo,
            InjectKind::Root => Self::Root,
        }
    }
}

/// Secret dari vault tidak pernah dikirim ke proses lokal.
const LOCAL_TAB: &str = "Password tersimpan hanya dikirim ke tab SSH";

/// Password tersimpan yang bisa dipilih user untuk prompt sudo atau root di tab ini.
#[tauri::command]
pub async fn ssh_inject_choices(
    sessions: State<'_, Sessions>,
    id: u32,
    prompt: InjectKind,
) -> Result<Vec<InjectChoice>, String> {
    let host = {
        let tabs = sessions.lock();
        let tab = tabs.get(&id).ok_or("Tab tidak ditemukan")?;
        tab.host.ok_or(LOCAL_TAB)?
    };
    let choices = sessions.vault.inject_choices(host, prompt.into());
    choices.await.map_err(|error| error.to_string())
}

/// Mengirim password tersimpan beserta Enter ke shell, langsung dari vault. Hanya dipanggil hotkey atau tombol
/// yang diklik user. `user` adalah profil user yang dipilih; tanpa itu password milik host tab ini yang dikirim. `false` =
/// user membatalkan dialognya.
#[tauri::command]
pub async fn ssh_inject(
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    prompter: State<'_, NativePrompter>,
    id: u32,
    kind: InjectKind,
    user: Option<Uuid>,
) -> Result<bool, String> {
    const NOT_CONNECTED: &str = "Password tidak dikirim karena tab belum tersambung";
    // Terikat ke koneksi saat ini: kalau selama dialog terbuka tab-nya menyambung ulang, password tidak ikut terkirim.
    // Sender-nya lemah, supaya dialog yang terbuka tidak menahan task tab yang sudah ditutup.
    let (host, connected, input) = {
        let tabs = sessions.lock();
        let tab = tabs.get(&id).ok_or("Tab tidak ditemukan")?;
        let host = tab.host.ok_or(LOCAL_TAB)?;
        (host, Arc::clone(&tab.connected), tab.input.downgrade())
    };
    if !connected.load(Ordering::Relaxed) {
        return Err(NOT_CONNECTED.to_owned());
    }
    let kind = SecretKind::from(kind);
    let owner = match user {
        None => host,
        Some(user) => {
            // Password host lain tidak bisa diminta lewat jalur ini.
            let known = sessions.vault.is_user(user).await;
            if !known.map_err(|error| error.to_string())? {
                return Err("Profil user tidak ditemukan".to_owned());
            }
            user
        }
    };
    let label = label(&sessions.profiles, owner, kind).await?;
    let dialogs = prompter.for_window(&window);
    let purpose = (texts::current().for_sending)(&label);
    let found = sessions
        .vault
        .find(owner, kind.secret_type(), &purpose, &dialogs);
    let secret = match found.await.map_err(|error| error.to_string())? {
        Found::Secret(secret) => secret.with_suffix(b'\r'),
        Found::Missing => {
            return Err(format!(
                "Belum tersimpan: {label}. Simpan lewat Edit host atau Kelola user"
            ));
        }
        Found::Cancelled => return Ok(false),
    };
    let input = input
        .upgrade()
        .filter(|_| connected.load(Ordering::Relaxed))
        .ok_or(NOT_CONNECTED)?;
    input
        .try_send(Input::Secret(secret))
        .map_err(|_| "Password tidak dikirim karena server belum menerima input sebelumnya")?;
    log::info!("Terkirim dari vault: {label}");
    Ok(true)
}

#[tauri::command]
pub fn ssh_resize(
    sessions: State<'_, Sessions>,
    id: u32,
    columns: u32,
    rows: u32,
) -> Result<(), String> {
    sessions.send(id, Input::Resize(pty_size(columns, rows)))
}

#[tauri::command]
pub fn ssh_ack(sessions: State<'_, Sessions>, id: u32, bytes: usize) {
    // Konfirmasi terakhir bisa tiba setelah tab ditutup.
    if let Some(tab) = sessions.lock().get(&id) {
        tab.screen.ack(bytes);
    }
}

#[tauri::command]
pub fn ssh_close(sessions: State<'_, Sessions>, edits: State<'_, Edits>, id: u32) {
    let mut tabs = sessions.lock();
    let Some(tab) = tabs.remove(&id) else {
        return;
    };
    // Task yang sedang menunggu UI harus ikut berhenti.
    tab.screen.credit.close();
    let Some(host) = tab.host else {
        return;
    };
    if !tabs.values().any(|other| other.host == Some(host)) {
        sessions.profiles.remove_temporary(host);
        let edits = edits.inner().clone();
        tauri::async_runtime::spawn(async move { edits.host_closed(host).await });
    }
}

struct Session<'a> {
    target: Target,
    directory: Option<String>,
    size: PtySize,
    /// Tanpa shell: koneksinya hanya untuk panel file.
    files_only: bool,
    connected: &'a AtomicBool,
    screen: &'a Screen,
    state: &'a Channel<TabState>,
    profiles: Arc<ProfileStore>,
    detected: Arc<Mutex<HashSet<Uuid>>>,
    files: &'a Files,
}

impl Session<'_> {
    /// Hasilnya exit code shell, atau `None` kalau koneksi berakhir tanpa exit code.
    async fn run(
        mut self,
        mut input: mpsc::Receiver<Input>,
        closed: oneshot::Receiver<()>,
        known_hosts: &Arc<KnownHosts>,
        prompter: &VaultPrompter<NativePrompter>,
    ) -> Result<Option<u32>, SshError> {
        let address = self.target.address();
        log::info!("{address}: menyambung");

        let target = self.target.clone();
        let connection = tokio::select! {
            result = connect(&target, known_hosts, prompter) => result?,
            () = self.wait_for_close(&mut input) => return Err(SshError::Cancelled),
        };
        let connection = Arc::new(connection);
        let shell = if self.files_only {
            None
        } else {
            Some(connection.open_shell(self.size).await?)
        };
        self.files
            .connected(&connection, address.clone(), self.directory.clone());
        log::info!("{address}: tersambung");
        self.connected.store(true, Ordering::Relaxed);
        let _ = self.state.send(TabState::Connected);
        self.mark_used();
        let _detection = self.detect_os(&connection);

        let exit = if let Some((mut output, shell_input)) = shell {
            if let Some(directory) = &self.directory {
                shell_input.write(change_directory(directory)).await?;
            }
            // Keduanya berjalan bersamaan: server yang tidak membaca input tidak boleh menahan output.
            tokio::select! {
                exit = self.pump_output(&mut output) => exit,
                result = pump_input(&mut input, &shell_input) => result.map(|()| None),
                _ = closed => Ok(None),
            }
        } else {
            // Tanpa shell, tidak ada output yang menandai koneksi putus, jadi koneksinya sendiri yang ditunggu.
            tokio::select! {
                () = connection.closed() => Err(SshError::Disconnected),
                () = self.wait_for_close(&mut input) => Ok(None),
                _ = closed => Ok(None),
            }
        };
        self.files.close().await;
        connection.close().await;
        exit
    }

    fn mark_used(&self) {
        mark_used(&self.profiles, self.target.profile);
    }

    /// Berjalan di samping sesi, dan berhenti bersamanya. Yang gagal dicoba lagi pada koneksi berikutnya. Tidak di tab
    /// tanpa shell: di server dengan `MaxSessions 1`, perintahnya bisa merebut satu-satunya channel dari panel file.
    fn detect_os(&self, connection: &Arc<Connection>) -> Option<Detection> {
        let id = self.target.profile;
        // OS profil sementara tidak bisa disimpan.
        if self.files_only || self.profiles.is_temporary(id) || !lock(&self.detected).insert(id) {
            return None;
        }
        let (connection, profiles) = (Arc::clone(connection), Arc::clone(&self.profiles));
        let (detected, state, address) = (
            Arc::clone(&self.detected),
            self.state.clone(),
            self.target.address(),
        );
        let task = tokio::spawn(async move {
            let Some(os) = connection.detect_os().await else {
                log::info!("{address}: OS tidak terdeteksi");
                lock(&detected).remove(&id);
                return;
            };
            log::info!("{address}: OS {}", os.label());
            let saved =
                spawn_blocking(move || profiles.update(|profiles| profiles.set_os(id, os))).await;
            match saved {
                Ok(Ok((_, true))) => {
                    let _ = state.send(TabState::Os);
                }
                Ok(Ok((_, false))) => {}
                Ok(Err(error)) => log::warn!("OS host gagal disimpan. {error}"),
                Err(_) => log::warn!("OS host gagal disimpan"),
            }
        });
        Some(Detection(task.abort_handle()))
    }

    /// Selama menyambung, dan di tab tanpa shell, ukuran terakhir diingat dan ketikan diabaikan.
    async fn wait_for_close(&mut self, input: &mut mpsc::Receiver<Input>) {
        while let Some(event) = input.recv().await {
            if let Input::Resize(size) = event {
                self.size = size;
            }
        }
    }

    async fn pump_output(&self, output: &mut ShellOutput) -> Result<Option<u32>, SshError> {
        let mut exit = None;
        let mut batch = Vec::new();
        let mut next_flush = Instant::now();
        loop {
            // Output pertama setelah jeda, misalnya echo ketikan, langsung dikirim karena batas waktunya sudah lewat.
            let event = if batch.is_empty() {
                Ok(output.next().await)
            } else {
                timeout_at(next_flush, output.next()).await
            };
            let ended = matches!(event, Ok(None));
            let waited = event.is_err();
            match event {
                Ok(Some(ShellEvent::Output(bytes))) => batch.extend(bytes),
                Ok(Some(ShellEvent::Exit(code))) => exit = Some(code),
                Ok(Some(ShellEvent::Refused)) => return Err(SshError::ShellRefused),
                Ok(None) | Err(_) => {}
            }
            if !batch.is_empty() && (ended || waited || batch.len() >= MAX_BATCH) {
                self.screen.print(std::mem::take(&mut batch)).await;
                next_flush = Instant::now() + FLUSH_INTERVAL;
            }
            if ended {
                return exit.map(Some).ok_or(SshError::Disconnected);
            }
        }
    }
}

/// Selesai saat tab ditutup.
async fn pump_input(input: &mut mpsc::Receiver<Input>, shell: &ShellInput) -> Result<(), SshError> {
    while let Some(event) = input.recv().await {
        match event {
            Input::Data(data) => shell.write(data).await?,
            Input::Secret(secret) => shell.write_secret(secret).await?,
            Input::Resize(size) => shell.resize(size).await?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc as std_mpsc;

    use termul_ssh::host_key::HostKeyInfo;

    use super::*;

    const DB: Uuid = Uuid::from_u128(1);
    const BASTION: Uuid = Uuid::from_u128(2);

    fn profiles(db: serde_json::Value) -> Profiles {
        let mut profiles = Profiles::default();
        let bastion = serde_json::json!({
            "id": BASTION, "name": "bastion", "host": "bastion", "port": 2222, "username": "dev"
        });
        for profile in [bastion, db] {
            let profile = serde_json::from_value(profile).unwrap();
            profiles.save(profile).unwrap();
        }
        profiles
    }

    #[test]
    fn tujuan_diambil_dari_profil_termasuk_jump_host() {
        let profiles = profiles(serde_json::json!({
            "id": DB, "name": "db", "host": "db", "port": 22, "username": "dev", "authMethod": "KEY",
            "privateKeyPath": "~/.ssh/uji", "jumpHostId": BASTION, "initialDirectory": "/srv"
        }));

        let (target, directory) = resolve(&profiles, DB).unwrap();

        assert_eq!((target.address().as_str(), target.profile), ("dev@db", DB));
        let key = env::home_dir().unwrap().join(".ssh/uji");
        assert_eq!(target.auth, AuthMethod::Key(key));
        let jump = target.jump.unwrap();
        assert_eq!(jump.address(), "dev@bastion:2222");
        assert_eq!(jump.profile, BASTION);
        assert_eq!(jump.auth, AuthMethod::DefaultKeys);
        assert_eq!(directory.as_deref(), Some("/srv"));
        assert!(resolve(&profiles, Uuid::from_u128(9)).is_err());
    }

    #[test]
    fn kegagalan_menjadi_notifikasi_singkat_dan_detailnya_hanya_di_log() {
        let unreachable = SshError::Unreachable {
            address: "dev@db".to_owned(),
            reason: "os error 10061".to_owned(),
        };
        let ending = Ending::new("dev@db", Err(unreachable));
        assert_eq!(ending.level(), Level::Warn);
        assert!(ending.detail.contains("os error 10061"));

        let notice = ending.notice;
        let state = serde_json::to_value(TabState::Ended {
            notice,
            lost: false,
        })
        .unwrap();
        let expected = serde_json::json!({
            "kind": "ended",
            "notice": { "message": "Tidak bisa tersambung ke dev@db", "severity": "error" },
            "lost": false
        });
        assert_eq!(state, expected);
    }

    #[test]
    fn hanya_koneksi_yang_putus_setelah_tersambung_yang_disambung_ulang_sendiri() {
        // Putus di tengah jalan.
        assert!(connection_lost(true, &Err(SshError::Disconnected)));
        // Gagal sebelum tersambung tidak dicoba lagi sendiri, misalnya password salah atau host key berubah.
        assert!(!connection_lost(false, &Err(SshError::Disconnected)));
        // `exit` di shell, tab ditutup, sambung ulang manual, dan shell yang ditolak server.
        assert!(!connection_lost(true, &Ok(Some(0))));
        assert!(!connection_lost(true, &Ok(None)));
        assert!(!connection_lost(true, &Err(SshError::Cancelled)));
        assert!(!connection_lost(true, &Err(SshError::ShellRefused)));
    }

    #[test]
    fn hanya_peringatan_host_key_yang_tidak_hilang_sendiri() {
        let presented = HostKeyInfo {
            host: "db".to_owned(),
            port: 22,
            algorithm: "ssh-ed25519".to_owned(),
            fingerprint: "SHA256:baru".to_owned(),
        };
        let changed = HostKeyRejection::Changed {
            presented: presented.clone(),
            known_fingerprints: vec!["SHA256:lama".to_owned()],
        };
        let cases = [
            (changed, Severity::Security),
            (
                HostKeyRejection::Revoked(presented.clone()),
                Severity::Security,
            ),
            (HostKeyRejection::RejectedByUser(presented), Severity::Error),
        ];
        for (rejection, severity) in cases {
            let ending = Ending::new("dev@db", Err(rejection.into()));
            assert_eq!(ending.notice.severity, severity);
        }
    }

    #[test]
    fn sesi_yang_selesai_atau_dibatalkan_bukan_kegagalan() {
        for result in [Ok(None), Ok(Some(1)), Err(SshError::Cancelled)] {
            let ending = Ending::new("dev@db", result);
            assert_eq!(ending.level(), Level::Info);
            assert_eq!(ending.notice.severity, Severity::Info);
            assert!(!ending.notice.message.is_empty());
        }
    }

    #[test]
    fn folder_awal_tidak_bisa_menjadi_perintah() {
        assert_eq!(
            change_directory("/srv/a'; reboot; '$(id)"),
            br"cd '/srv/a'\''; reboot; '\''$(id)'"
                .iter()
                .chain(b"\r")
                .copied()
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn output_menunggu_konfirmasi_ui_dan_ack_berlebih_diabaikan() {
        let (sender, received) = std_mpsc::channel();
        let screen = Arc::new(Screen::new(Channel::new(move |_| {
            let _ = sender.send(());
            Ok(())
        })));
        let runtime = tokio::runtime::Builder::new_multi_thread().build().unwrap();
        let writer = Arc::clone(&screen);
        runtime.spawn(async move {
            for _ in 0..5 {
                writer.print(vec![0; MAX_IN_FLIGHT / 2]).await;
            }
        });
        let arrived = || {
            std::iter::from_fn(|| received.recv_timeout(Duration::from_millis(200)).ok()).count()
        };

        assert_eq!(arrived(), 2);
        screen.ack(usize::MAX); // Paling banyak mengembalikan yang memang sedang dikirim.
        assert_eq!(arrived(), 2);
        screen.credit.close();
        assert_eq!(arrived(), 0);
    }
}
