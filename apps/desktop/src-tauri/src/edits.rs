//! Membuka file server di aplikasi lokal: diedit, dengan upload setiap kali disimpan, atau hanya dilihat (ADR 0012).
//!
//! Salinannya ada di folder cache yang hanya bisa dibuka user ini. Webview hanya menyebut path di server; path lokal, editor,
//! dan aplikasi yang membukanya ditentukan di sini. Perubahan yang belum terunggah tidak pernah dihapus tanpa persetujuan,
//! juga setelah tab atau aplikasi ditutup.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex as StdMutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tempfile::TempDir;
use termul_core::AppPaths;
use termul_core::config::{ConfigStore, OpenWith, ProgramChoice};
use termul_core::editors::{self, Editor};
use termul_core::files::write_atomic;
use termul_core::{Secret, hooks};
use termul_platform::{associated, file_icon, folder, open_copy, open_with, private_dir};
use termul_sftp::edit::{self, Synced, Uploaded};
use termul_sftp::paths::{copy_name, is_entry, name};
use termul_sftp::root::Password;
use termul_sftp::{Remote, Sftp, SftpError};
use tokio::sync::Mutex;
use tokio::task::spawn_blocking;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::prompts::{NativePrompter, printable};
use crate::sftp::{Files, FilesError, INVALID_PATH, Progress, Reporter, Throttle, not_for_ftp};
use crate::ssh::Sessions;
use crate::texts;
use crate::vault::{Found, SecretKind, Vault};

/// File lokal dianggap selesai disimpan kalau tidak berubah selama satu selang ini.
const WATCH_INTERVAL: Duration = Duration::from_millis(500);
const MAX_EDITS: usize = 50;
const LEFT_OVER: &str = "Belum terunggah saat TermUL terakhir ditutup";

/// Cukup untuk mengetahui bahwa file lokal disimpan lagi. Isinya baru dibaca setelah ini berubah.
type Stamp = (SystemTime, u64);

async fn stamp(path: &Path) -> Option<Stamp> {
    let found = tokio::fs::metadata(path).await.ok()?;
    Some((found.modified().ok()?, found.len()))
}

/// Yang disimpan di samping salinan, supaya perubahan yang belum terunggah bisa dilanjutkan setelah aplikasi dibuka lagi.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    host: Uuid,
    /// Profil bisa diubah ke server lain, dan perubahan ini tidak boleh terkirim ke sana.
    address: String,
    remote: String,
    synced: Synced,
    /// Dipasang lewat sudo.
    #[serde(default)]
    root: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Status {
    Editing,
    Uploading,
    /// Ada perubahan yang belum terunggah.
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditRow {
    id: u32,
    /// Profil host-nya, supaya UI tahu edit mana yang ikut ditutup bersama tab terakhir host itu.
    host: Uuid,
    address: String,
    path: String,
    status: Status,
    /// Sebab kegagalan terakhir.
    message: Option<String>,
    /// Upload terakhir, milidetik sejak 1970.
    uploaded: Option<u64>,
    /// Dipasang lewat sudo.
    root: bool,
    /// Kemajuan upload yang sedang berjalan. Lewat sudo, isinya dikirim dulu ke file sementara, lalu dipasang script.
    sent: Option<Sent>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Sent {
    done: u64,
    total: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EditEvent {
    /// Daftar lengkap setelah ada yang berubah.
    Changed {
        edits: Vec<EditRow>,
    },
    #[serde(rename_all = "camelCase")]
    Uploaded {
        host: Uuid,
        path: String,
        /// CRLF dari editor diganti LF.
        line_endings: bool,
        /// Backup isi lama, kalau dipasang lewat sudo.
        backup: Option<String>,
    },
    Failed {
        path: String,
        message: String,
    },
}

struct Edit {
    id: u32,
    host: Uuid,
    address: String,
    remote: String,
    /// Berisi satu file.
    directory: PathBuf,
    local: PathBuf,
    /// Dipegang selama mengunggah, jadi hanya ada satu upload per file.
    synced: Mutex<Synced>,
    /// Dipasang lewat sudo. Bisa dinyalakan setelah dibuka, dengan "Edit sebagai root".
    root: AtomicBool,
    row: StdMutex<EditRow>,
    finished: CancellationToken,
}

impl Edit {
    fn new(id: u32, directory: PathBuf, record: Record, message: Option<String>) -> Self {
        Self {
            id,
            row: StdMutex::new(EditRow {
                id,
                host: record.host,
                address: record.address.clone(),
                path: record.remote.clone(),
                status: if message.is_some() {
                    Status::Failed
                } else {
                    Status::Editing
                },
                message,
                uploaded: None,
                root: record.root,
                sent: None,
            }),
            root: AtomicBool::new(record.root),
            host: record.host,
            address: record.address,
            local: directory.join(copy_name(name(&record.remote))),
            remote: record.remote,
            directory,
            synced: Mutex::new(record.synced),
            finished: CancellationToken::new(),
        }
    }

    fn label(&self) -> String {
        format!("{}: edit {}", self.address, printable(&self.remote))
    }

    fn is_root(&self) -> bool {
        self.root.load(Ordering::Relaxed)
    }

    async fn save_record(&self, synced: &Synced) {
        let record = Record {
            host: self.host,
            address: self.address.clone(),
            remote: self.remote.clone(),
            synced: synced.clone(),
            root: self.is_root(),
        };
        let path = record_file(&self.directory);
        let saved = spawn_blocking(move || write_record(&path, &record)).await;
        if let Err(error) = saved.map_err(io::Error::from).and_then(|saved| saved) {
            // Akibatnya hanya pertanyaan konflik kalau aplikasi dibuka lagi.
            log::warn!("{}: catatannya gagal disimpan. {error}", self.label());
        }
    }
}

fn record_file(directory: &Path) -> PathBuf {
    directory.with_extension("json")
}

fn write_record(path: &Path, record: &Record) -> io::Result<()> {
    write_atomic(path, &serde_json::to_vec(record)?)
}

/// Menghapus salinan dulu: kalau gagal, catatannya masih ada dan dicoba lagi saat aplikasi dibuka.
fn remove_copy(directory: &Path) -> io::Result<()> {
    match fs::remove_dir_all(directory) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    match fs::remove_file(record_file(directory)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

async fn remove_in_background(directory: PathBuf) {
    let removed = spawn_blocking(move || remove_copy(&directory)).await;
    if let Err(error) = removed.map_err(io::Error::from).and_then(|removed| removed) {
        log::warn!("Salinan file server belum terhapus, dicoba lagi saat TermUL ditutup. {error}");
    }
}

/// Menghapus semua salinan yang tidak berisi perubahan, dan mengembalikan sisanya. Hanya boleh dipanggil saat tidak ada yang
/// sedang membuka file.
fn sweep(edits: &Path) -> Vec<(PathBuf, Record)> {
    let Ok(entries) = fs::read_dir(edits) else {
        return Vec::new(); // Belum pernah dipakai.
    };
    let mut pending = Vec::new();
    for directory in entries.flatten().map(|entry| entry.path()) {
        if !directory.is_dir() {
            continue;
        }
        let record = match fs::read(record_file(&directory)) {
            Ok(bytes) => match serde_json::from_slice::<Record>(&bytes) {
                Ok(record) => Some(record),
                Err(_) => {
                    log::warn!(
                        "Catatan {} tidak terbaca, jadi salinannya dibiarkan",
                        directory.display()
                    );
                    continue;
                }
            },
            // Aplikasi berhenti sebelum file-nya selesai diunduh, jadi belum sempat diedit.
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(_) => continue,
        };
        if let Some(record) = record {
            match fs::read(directory.join(copy_name(name(&record.remote)))) {
                Ok(content) if record.synced.is_changed(&content) => {
                    pending.push((directory, record));
                    continue;
                }
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    pending.push((directory, record));
                    continue;
                }
                _ => {}
            }
        }
        if let Err(error) = remove_copy(&directory) {
            log::warn!("{} tidak bisa dihapus. {error}", directory.display());
        }
    }
    pending
}

struct Inner {
    edits_dir: PathBuf,
    views_dir: PathBuf,
    config: Arc<ConfigStore>,
    edits: StdMutex<BTreeMap<u32, Arc<Edit>>>,
    next: AtomicU32,
    ui: StdMutex<Option<Channel<EditEvent>>>,
    /// Salinan "Lihat saja", per host.
    views: StdMutex<Vec<(Uuid, PathBuf)>>,
}

#[derive(Clone)]
pub struct Edits(Arc<Inner>);

impl Edits {
    pub fn new(paths: &AppPaths, config: Arc<ConfigStore>) -> Self {
        Self(Arc::new(Inner {
            edits_dir: paths.cache_dir().join("edit"),
            views_dir: paths.cache_dir().join("lihat"),
            config,
            edits: StdMutex::default(),
            next: AtomicU32::new(1),
            ui: StdMutex::default(),
            views: StdMutex::default(),
        }))
    }

    /// Dipanggil sekali saat aplikasi mulai, sebelum UI bisa membuka file.
    pub fn restore(&self, app: &AppHandle) {
        for (directory, record) in self.leftovers() {
            log::warn!(
                "{}: {} belum terunggah. Salinannya di {}",
                record.address,
                printable(&record.remote),
                directory.display()
            );
            self.add(app, directory, record, Some(LEFT_OVER.to_owned()));
        }
    }

    /// Menghapus salinan yang tidak lagi dibutuhkan saat aplikasi ditutup.
    pub fn clean(&self) {
        self.leftovers();
    }

    /// Menghapus salinan yang tidak lagi dibutuhkan, dan mengembalikan yang berisi perubahan.
    fn leftovers(&self) -> Vec<(PathBuf, Record)> {
        match fs::remove_dir_all(&self.0.views_dir) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                log::warn!("Salinan yang dilihat belum terhapus semua. {error}");
            }
            _ => {}
        }
        sweep(&self.0.edits_dir)
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<u32, Arc<Edit>>> {
        self.0.edits.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn find(&self, host: Uuid, address: &str, remote: &str) -> Option<Arc<Edit>> {
        let edits = self.lock();
        let found = edits
            .values()
            .find(|edit| edit.host == host && edit.address == address && edit.remote == remote);
        found.cloned()
    }

    fn get(&self, id: u32) -> Result<Arc<Edit>, String> {
        let found = self.lock().get(&id).cloned();
        found.ok_or_else(|| "File ini sudah selesai diedit".to_owned())
    }

    fn rows(&self) -> Vec<EditRow> {
        let edits = self.lock();
        let row = |edit: &Arc<Edit>| {
            let row = edit.row.lock().unwrap_or_else(PoisonError::into_inner);
            row.clone()
        };
        edits.values().map(row).collect()
    }

    fn send(&self, event: EditEvent) {
        let ui = self.0.ui.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(ui) = &*ui {
            // Gagal hanya kalau webview sudah ditutup.
            let _ = ui.send(event);
        }
    }

    fn send_rows(&self) {
        let edits = self.rows();
        self.send(EditEvent::Changed { edits });
    }

    fn update(&self, edit: &Edit, change: impl FnOnce(&mut EditRow)) {
        change(&mut edit.row.lock().unwrap_or_else(PoisonError::into_inner));
        self.send_rows();
    }

    fn add(
        &self,
        app: &AppHandle,
        directory: PathBuf,
        record: Record,
        message: Option<String>,
    ) -> Arc<Edit> {
        let id = self.0.next.fetch_add(1, Ordering::Relaxed);
        let edit = Arc::new(Edit::new(id, directory, record, message));
        self.lock().insert(id, Arc::clone(&edit));
        self.send_rows();
        let (edits, app, watched) = (self.clone(), app.clone(), Arc::clone(&edit));
        tauri::async_runtime::spawn(async move {
            tokio::select! {
                () = watched.finished.cancelled() => {}
                () = edits.watch(&app, &watched) => {}
            }
        });
        edit
    }

    /// Memeriksa waktu dan ukuran secara berkala, bukan lewat notifikasi OS: banyak editor menyimpan dengan mengganti
    /// file-nya, dan satu file cukup murah diperiksa.
    async fn watch(&self, app: &AppHandle, edit: &Edit) {
        let mut handled = stamp(&edit.local).await;
        let mut previous = handled;
        loop {
            tokio::time::sleep(WATCH_INTERVAL).await;
            let current = stamp(&edit.local).await;
            // Tidak ada selama editor menggantinya.
            if current.is_some()
                && current == previous
                && current != handled
                && self.sync(app, edit, false).await
            {
                handled = current;
            }
            previous = current;
        }
    }

    /// Mengunggah perubahan kalau ada. `false` kalau file lokalnya belum bisa dibaca. `asked` kalau user sendiri yang
    /// meminta upload ini, jadi file besar tidak ditanyakan lagi.
    async fn sync(&self, app: &AppHandle, edit: &Edit, asked: bool) -> bool {
        let mut synced = edit.synced.lock().await;
        let total = match edit::read(&edit.local).await {
            // Biasanya masih ditulis editor.
            Err(SftpError::LocalRead { .. }) => return false,
            Ok(content) if !synced.is_changed(&content) => {
                // Juga kalau perubahan yang gagal terunggah sudah dibatalkan di editor.
                self.update(edit, |row| {
                    row.status = Status::Editing;
                    row.message = None;
                });
                return true;
            }
            Ok(content) => synced.upload_size(&content),
            Err(_) => 0,
        };
        if asks_large(total, asked) {
            let agreed = match native_prompter(app) {
                Ok(prompter) => {
                    prompter
                        .large_edit(&edit.address, &edit.remote, total, false)
                        .await
                }
                Err(_) => false,
            };
            if !agreed {
                let message =
                    "Tidak diunggah karena ukurannya. Unggah dari daftar file yang diedit"
                        .to_owned();
                log::info!("{}: {message}", edit.label());
                self.update(edit, |row| {
                    row.status = Status::Failed;
                    row.message = Some(message);
                });
                return true;
            }
        }
        self.update(edit, |row| {
            row.status = Status::Uploading;
            row.sent = Some(Sent { done: 0, total });
        });
        let throttle = Throttle::new();
        let progress = |done: u64| {
            if throttle.ready() {
                let sent = Sent {
                    done,
                    total: total.max(done),
                };
                self.update(edit, |row| row.sent = Some(sent));
            }
        };
        let uploaded = upload(app, edit, &synced, &progress).await;
        self.update(edit, |row| row.sent = None);
        match uploaded {
            Ok((next, uploaded)) => {
                edit.save_record(&next).await;
                *synced = next;
                let now = SystemTime::now().duration_since(UNIX_EPOCH);
                let now = now.ok().and_then(|now| u64::try_from(now.as_millis()).ok());
                self.update(edit, |row| {
                    row.status = Status::Editing;
                    row.message = None;
                    row.uploaded = now;
                });
                if let Uploaded::Done {
                    bytes,
                    line_endings,
                    backup,
                } = uploaded
                {
                    match &backup {
                        Some(backup) => log::info!(
                            "{}: {bytes} byte dipasang dengan sudo. Backup {}",
                            edit.label(),
                            printable(backup)
                        ),
                        None => log::info!("{}: {bytes} byte terunggah", edit.label()),
                    }
                    self.send(EditEvent::Uploaded {
                        host: edit.host,
                        path: edit.remote.clone(),
                        line_endings,
                        backup,
                    });
                }
            }
            Err(error) => {
                let message = error.to_string();
                log::warn!("{} gagal diunggah. {}", edit.label(), printable(&message));
                self.update(edit, |row| {
                    row.status = Status::Failed;
                    row.message = Some(message.clone());
                });
                self.send(EditEvent::Failed {
                    path: edit.remote.clone(),
                    message,
                });
            }
        }
        true
    }

    /// Menghapus salinannya dan berhenti memantau. Tanpa `force`, hanya kalau tidak ada perubahan yang belum terunggah.
    async fn finish(&self, edit: &Edit, force: bool) -> bool {
        // Menunggu upload yang sedang berjalan.
        let synced = edit.synced.lock().await;
        if !force && has_changes(edit, &synced).await {
            return false;
        }
        edit.finished.cancel();
        if self.lock().remove(&edit.id).is_some() {
            remove_in_background(edit.directory.clone()).await;
            self.send_rows();
        }
        true
    }

    /// Tab terakhir untuk `host` ditutup, jadi simpanan berikutnya di editor tidak akan terkirim.
    pub async fn host_closed(&self, host: Uuid) {
        let views: Vec<_> = {
            let mut views = self.0.views.lock().unwrap_or_else(PoisonError::into_inner);
            views.extract_if(.., |(owner, _)| *owner == host).collect()
        };
        for (_, directory) in views {
            remove_in_background(directory).await;
        }
        let edits: Vec<_> = {
            let edits = self.lock();
            let of_host = edits.values().filter(|edit| edit.host == host);
            of_host.cloned().collect()
        };
        for edit in edits {
            if self.finish(&edit, false).await {
                continue;
            }
            let message = "Tab-nya ditutup sebelum perubahan terunggah".to_owned();
            log::warn!("{}: {message}", edit.label());
            self.update(&edit, |row| {
                row.status = Status::Failed;
                row.message = Some(message.clone());
            });
            self.send(EditEvent::Failed {
                path: edit.remote.clone(),
                message,
            });
        }
    }

    /// Daftar editor pilihan user. Pengaturan lama yang hanya satu editor menjadi daftar berisi satu.
    fn editors(&self) -> Vec<Editor> {
        let config = self.0.config.load();
        if !config.editors.is_empty() {
            return config.editors;
        }
        config
            .editor
            .map(|program| vec![editor_from(program)])
            .unwrap_or_default()
    }

    /// Editor untuk file bernama `name`: yang pertama dengan mask cocok, atau yang ditemukan sendiri.
    fn editor_for(&self, name: &str) -> Option<Editor> {
        let usable: Vec<_> = self.editors().into_iter().filter(is_usable).collect();
        let matched = editors::for_file(&usable, name).cloned();
        matched.or_else(|| {
            let found = open_copy::find_editor()?
                .into_os_string()
                .into_string()
                .ok()?;
            Some(editor_from(found))
        })
    }

    /// `launch` akan menolak file bernama `file_name` kalau isinya bukan teks: tanpa program pilihan untuk jenisnya, dengan
    /// program bawaan Windows, dan jenisnya dijalankan Windows.
    fn refuses_unless_text(&self, file_name: &str) -> bool {
        let config = self.0.config.load();
        let chosen =
            associated::type_key(file_name).is_some_and(|key| config.programs.contains_key(&key));
        !chosen
            && config.settings.open_with == OpenWith::System
            && associated::handler(Path::new(file_name)) == associated::Handler::Unsafe
    }

    /// Dengan program pilihan user untuk jenis file itu, atau dengan program yang dikaitkan OS atau editor, sesuai
    /// pengaturan. Jenis file yang dijalankan OS tidak pernah dibuka dengan penjalan script. `viewing` untuk salinan yang
    /// hanya dilihat. `chosen` dari "Buka dengan", dan kalau gagal tidak diganti program lain.
    pub(crate) async fn launch(
        &self,
        file: &Path,
        viewing: bool,
        chosen: Option<&ProgramChoice>,
    ) -> Result<(), OpenError> {
        let (edits, file, chosen) = (self.clone(), file.to_owned(), chosen.cloned());
        let launched = spawn_blocking(move || {
            let config = edits.0.config.load();
            if let Some(choice) = &chosen {
                return launch_with(&edits.editors(), choice, &file).map_err(OpenError::Launch);
            }
            let saved =
                extension_of(&file).and_then(|extension| config.programs.get(&extension).cloned());
            if let Some(choice) = saved {
                match launch_with(&edits.editors(), &choice, &file) {
                    Ok(()) => return Ok(()),
                    Err(error) => log::warn!(
                        "{} gagal dibuka, jadi memakai bawaannya. {error}",
                        choice.label
                    ),
                }
            }
            let opened = match config.settings.open_with {
                OpenWith::System => associated::open(&file),
                OpenWith::Editor if viewing && open_copy::is_viewable(&file) => {
                    open_copy::view(&file).map(|()| true)
                }
                OpenWith::Editor => Ok(false),
            };
            match opened {
                Ok(true) => return Ok(()),
                // Windows akan menjalankannya, misalnya .jar atau .exe. Teks seperti .sh masih berguna di editor.
                Ok(false)
                    if config.settings.open_with == OpenWith::System
                        && !edit::looks_like_text(&file) =>
                {
                    return Err(OpenError::Runnable);
                }
                Ok(false) => {}
                Err(error) => {
                    log::warn!("Program bawaan gagal dibuka, jadi memakai editor. {error}")
                }
            }
            let name = file
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
            let editor = edits.editor_for(&name.unwrap_or_default());
            run_editor(&editor.ok_or(OpenError::NoEditor)?, &file).map_err(OpenError::Launch)
        });
        launched
            .await
            .map_err(|error| OpenError::Launch(error.into()))?
    }

    async fn open(
        &self,
        app: &AppHandle,
        source: &Source<'_>,
        how: How,
        chosen: Option<&ProgramChoice>,
    ) -> Result<Opened, OpenError> {
        let Source { host, files, .. } = *source;
        // Edit sebagai root memakai sudo lewat SSH (ADR 0018).
        if how == How::Root {
            source.sftp()?;
        }
        if how != How::View
            && let Some(edit) = self.find(host, files.address(), &source.remote)
        {
            if how == How::Root && !edit.root.swap(true, Ordering::Relaxed) {
                // Perubahan yang tadi ditolak ikut terpasang pada simpan berikutnya.
                edit.save_record(&*edit.synced.lock().await).await;
                self.update(&edit, |row| row.root = true);
                log::info!("{}: dialihkan ke sudo", edit.label());
            }
            self.refresh(app, files, &edit).await?;
            self.launch(&edit.local, false, chosen).await?;
            return Ok(Opened::Edit);
        }
        // Sebelum mengunduh: file yang akan ditolak `launch` tidak perlu diunduh dulu. Lewat FTP awal file tidak bisa
        // dibaca tanpa memutus transfernya, jadi diperiksa `launch` setelah diunduh.
        if chosen.is_none()
            && self.refuses_unless_text(name(&source.remote))
            && let Some(sftp) = source.server.sftp()
        {
            match sftp.peek(&source.remote, edit::TEXT_SNIFF).await {
                Ok(start) if !edit::is_text_start(&start) => return Err(OpenError::Runnable),
                // Yang tidak bisa dibaca dulu, misalnya file root, diperiksa `launch` setelah diunduh.
                _ => {}
            }
        }
        let view_first =
            how == How::Auto && open_copy::is_viewable(Path::new(&copy_name(name(&source.remote))));
        if how == How::View || view_first {
            self.view(app, source, chosen, false).await?;
            return Ok(Opened::View);
        }
        if self.lock().len() >= MAX_EDITS {
            return Err(OpenError::TooMany);
        }
        let mut root = how == How::Root;
        if !root {
            match source.server.require_replaceable(&source.remote).await {
                Err(SftpError::Denied(_) | SftpError::OwnerWouldChange(_)) => {
                    // Host FTP tidak punya sudo, jadi langsung dibuka sebagai Lihat saja.
                    if source.server.sftp().is_none()
                        || !ask_root(app, files.address(), &source.remote).await
                    {
                        self.view(app, source, chosen, false).await?;
                        return Ok(Opened::ReadOnly);
                    }
                    root = true;
                }
                checked => checked?,
            }
        }

        if source.total > edit::LARGE_SIZE {
            let prompter = native_prompter(app)?;
            let place = files.address();
            if !prompter
                .large_edit(place, &source.remote, source.total, true)
                .await
            {
                return Err(OpenError::Declined);
            }
        }

        let directory = self.new_copy(self.0.edits_dir.clone()).await?;
        let local = directory.path().join(copy_name(name(&source.remote)));
        let report = |done| source.report(done);
        let downloaded = Synced::download(&source.server, &source.remote, &local, &report).await;
        let (synced, is_text) = match downloaded {
            // Misalnya file root bermode 600: dibaca lewat sudo juga.
            Err(SftpError::Denied(_)) if root => {
                let connection = files.connection()?;
                let sftp = source.sftp()?;
                let read = |password| {
                    Synced::download_as_root(
                        &sftp,
                        &connection,
                        &source.remote,
                        &local,
                        password,
                        &report,
                    )
                };
                with_sudo(app, host, files.address(), &source.remote, read).await?
            }
            downloaded => downloaded?,
        };
        if how == How::Auto && !is_text {
            return Err(OpenError::NotText);
        }
        // Bisa sudah dibuka lebih dulu selama mengunduh, misalnya karena diklik berkali-kali.
        if let Some(edit) = self.find(host, files.address(), &source.remote) {
            self.launch(&edit.local, false, chosen).await?;
            return Ok(Opened::Edit);
        }
        let record = Record {
            host,
            address: files.address().to_owned(),
            remote: source.remote.clone(),
            synced,
            root,
        };
        write_record(&record_file(directory.path()), &record).map_err(OpenError::Copy)?;
        let edit = self.add(app, directory.keep(), record, None);
        if let Err(error) = self.launch(&edit.local, false, chosen).await {
            self.finish(&edit, true).await;
            return Err(error);
        }
        Ok(Opened::Edit)
    }

    /// Mengambil versi terbaru dari server, kecuali kalau salinan lokalnya berisi perubahan.
    async fn refresh(&self, app: &AppHandle, files: &Files, edit: &Edit) -> Result<(), OpenError> {
        let server = files.worker().await?;
        let mut synced = edit.synced.lock().await;
        if has_changes(edit, &synced).await
            || server.version(&edit.remote).await? == synced.version()
        {
            return Ok(());
        }
        let downloaded = Synced::download(&server, &edit.remote, &edit.local, &|_| {}).await;
        let (next, _) = match downloaded {
            Err(SftpError::Denied(_)) if edit.is_root() => {
                let connection = files.connection()?;
                let sftp = server.sftp().ok_or_else(not_for_ftp)?;
                let read = |password| {
                    Synced::download_as_root(
                        &sftp,
                        &connection,
                        &edit.remote,
                        &edit.local,
                        password,
                        &|_| {},
                    )
                };
                with_sudo(app, edit.host, &edit.address, &edit.remote, read).await?
            }
            downloaded => downloaded?,
        };
        edit.save_record(&next).await;
        *synced = next;
        Ok(())
    }

    /// Salinan yang perubahannya tidak diunggah.
    /// `root`: file yang tidak bisa dibaca user yang login disalin lewat sudo.
    async fn view(
        &self,
        app: &AppHandle,
        source: &Source<'_>,
        chosen: Option<&ProgramChoice>,
        root: bool,
    ) -> Result<(), OpenError> {
        let directory = self.new_copy(self.0.views_dir.clone()).await?;
        let local = directory.path().join(copy_name(name(&source.remote)));
        let report = |done| source.report(done);
        match source
            .server
            .download_to(&source.remote, &local, &report)
            .await
        {
            Err(SftpError::Denied(_)) if root => {
                let connection = source.files.connection()?;
                let sftp = source.sftp()?;
                let read = |password| {
                    sftp.read_as_root(&connection, &source.remote, &local, password, &report)
                };
                with_sudo(
                    app,
                    source.host,
                    source.files.address(),
                    &source.remote,
                    read,
                )
                .await?;
            }
            Err(SftpError::Denied(path)) => return Err(OpenError::Unreadable(path)),
            downloaded => {
                downloaded?;
            }
        }
        let copy = local.clone();
        let prepared = spawn_blocking(move || {
            open_copy::mark_untrusted(&copy);
            // Editor menampilkannya sebagai read-only, jadi jelas bahwa perubahannya tidak terkirim.
            let mut permissions = fs::metadata(&copy)?.permissions();
            permissions.set_readonly(true);
            fs::set_permissions(&copy, permissions)
        });
        let prepared = prepared.await.map_err(io::Error::from);
        prepared
            .and_then(|prepared| prepared)
            .map_err(OpenError::Copy)?;
        self.launch(&local, true, chosen).await?;
        let mut views = self.0.views.lock().unwrap_or_else(PoisonError::into_inner);
        views.push((source.host, directory.keep()));
        Ok(())
    }

    /// Folder baru untuk satu salinan, jadi salinan lain tidak pernah tertimpa. Terhapus kalau tidak jadi dipakai.
    async fn new_copy(&self, parent: PathBuf) -> Result<TempDir, OpenError> {
        let created = spawn_blocking(move || {
            private_dir::create(&parent)?;
            // Tanpa titik di namanya, karena nama catatannya dibuat dengan mengganti ekstensi.
            tempfile::Builder::new()
                .prefix("salinan-")
                .tempdir_in(parent)
        });
        let created = created.await.map_err(io::Error::from);
        created.and_then(|created| created).map_err(OpenError::Copy)
    }
}

/// Jenis file yang bisa diberi program sendiri. Kosong untuk file tanpa ekstensi.
fn extension_of(file: &Path) -> Option<String> {
    associated::type_key(file.file_name()?.to_str()?)
}

fn is_valid_key(key: &str) -> bool {
    key.is_empty() || file_icon::is_valid_extension(key)
}

/// Program dari daftar "Buka dengan", atau program lain yang dipilih user lewat dialog native.
/// Id pilihan "Buka dengan" untuk editor dari daftar user.
const EDITOR_PREFIX: &str = "editor:";

/// Editor dengan program biasa yang ada di komputer ini, bukan penjalan script.
fn is_usable(editor: &Editor) -> bool {
    let program = Path::new(&editor.program);
    open_copy::is_editor(program) && !associated::is_script_host(program)
}

fn editor_from(program: String) -> Editor {
    let name = Path::new(&program)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned());
    Editor {
        name: name.unwrap_or_else(|| "Editor".to_owned()),
        program,
        arguments: String::new(),
        mask: editors::ALL.to_owned(),
    }
}

fn run_editor(editor: &Editor, file: &Path) -> io::Result<()> {
    if !is_usable(editor) || !file.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("editor {} tidak bisa dipakai", editor.name),
        ));
    }
    let arguments = editor.arguments_for(&file.to_string_lossy());
    let arguments: Vec<_> = arguments
        .into_iter()
        .map(std::ffi::OsString::from)
        .collect();
    open_copy::run_editor(Path::new(&editor.program), &arguments)
}

fn launch_with(editors: &[Editor], choice: &ProgramChoice, file: &Path) -> io::Result<()> {
    if let Some(name) = choice.id.strip_prefix(EDITOR_PREFIX) {
        let editor = editors.iter().find(|editor| editor.name == name);
        let editor = editor
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "editor itu sudah dihapus"))?;
        return run_editor(editor, file);
    }
    match open_with::open(file, &choice.id) {
        // Program lain yang dipilih lewat dialog tidak ada di daftar OS, dan program biasa bisa dijalankan langsung.
        Err(error) => {
            let program = Path::new(&choice.id);
            if open_copy::is_editor(program) && !associated::is_script_host(program) {
                open_copy::edit(program, file)
            } else {
                Err(error)
            }
        }
        Ok(()) => Ok(()),
    }
}

/// File sebesar `total` byte perlu disetujui dulu setiap kali disimpan. `asked` kalau user sendiri yang meminta upload
/// ini dari daftar file yang diedit.
fn asks_large(total: u64, asked: bool) -> bool {
    total > edit::LARGE_SIZE && !asked
}

async fn has_changes(edit: &Edit, synced: &Synced) -> bool {
    match edit::read(&edit.local).await {
        Ok(content) => synced.is_changed(&content),
        Err(SftpError::LocalRead { source, .. }) => source.kind() != io::ErrorKind::NotFound,
        Err(_) => true,
    }
}

/// Dijalankan dari salinan `synced`, jadi persetujuan menimpa tidak terbawa kalau upload-nya gagal.
async fn upload(
    app: &AppHandle,
    edit: &Edit,
    synced: &Synced,
    progress: &(dyn Fn(u64) + Sync),
) -> Result<(Synced, Uploaded), FilesError> {
    let mut next = synced.clone();
    // Diketik user sekali untuk simpan ini, dan dipakai lagi kalau perlu konfirmasi konflik.
    let mut typed: Option<Secret> = None;
    loop {
        let sessions = app.state::<Sessions>();
        let files = sessions.online(edit.host, &edit.address);
        let files = files.ok_or(FilesError::NotConnected)?;
        let uploaded = if edit.is_root() {
            let hook = validation_hook(app, &edit.remote);
            let password = match &typed {
                Some(secret) => Password::Typed(Secret::new(secret.expose().to_vec())),
                None => stored_sudo_password(app, edit.host, &edit.remote).await?,
            };
            let installed = files
                .upload_edit_as_root(
                    &mut next,
                    &edit.local,
                    &edit.remote,
                    &hook,
                    password,
                    progress,
                )
                .await;
            if let Err(FilesError::Sftp(SftpError::SudoPasswordNeeded)) = installed {
                let prompter = native_prompter(app)?;
                let secret = prompter.sudo_password(&edit.address).await;
                typed =
                    Some(secret.ok_or_else(|| {
                        FilesError::Message("Password sudo tidak diisi".to_owned())
                    })?);
                continue;
            }
            installed
        } else {
            files
                .upload_edit(&mut next, &edit.local, &edit.remote, progress)
                .await
        };
        match uploaded {
            Err(FilesError::Sftp(error @ SftpError::Changed(_))) => {
                let current = files.version(&edit.remote).await?;
                let prompter = native_prompter(app)?;
                let is_gone = current.is_none();
                if !prompter
                    .replace_changed(&edit.address, &edit.remote, is_gone)
                    .await
                {
                    return Err(error.into());
                }
                // Hanya versi ini. Kalau berubah lagi selama dialog terbuka, ditanyakan lagi.
                next.accept(current);
            }
            result => return Ok((next, result?)),
        }
    }
}

fn native_prompter(app: &AppHandle) -> Result<NativePrompter, FilesError> {
    let window = app
        .get_webview_window("main")
        .ok_or(FilesError::NotConnected)?;
    Ok(app.state::<NativePrompter>().for_window(&window))
}

/// `true` kalau user memilih edit lewat sudo.
async fn ask_root(app: &AppHandle, place: &str, path: &str) -> bool {
    match native_prompter(app) {
        Ok(prompter) => prompter.edit_as_root(place, path).await,
        Err(_) => false,
    }
}

/// Hook validasi untuk `path` dari `config.json`, atau kosong.
fn validation_hook(app: &AppHandle, path: &str) -> String {
    let config = app.state::<Edits>().0.config.load();
    let hooks = hooks::effective(config.validation_hooks.as_deref());
    hooks::find(&hooks, path)
        .map(|hook| hook.command.clone())
        .unwrap_or_default()
}

/// Password sudo dari vault, seperti hotkey sudo. Kalau tidak tersimpan, `sudo -n` dicoba dulu.
async fn stored_sudo_password(
    app: &AppHandle,
    host: Uuid,
    path: &str,
) -> Result<Password, FilesError> {
    let vault = Arc::clone(&app.state::<Arc<Vault>>());
    let prompter = native_prompter(app)?;
    let purpose = (texts::current().for_sudo_file)(&printable(path));
    let found = vault.find(host, SecretKind::Sudo.secret_type(), &purpose, &prompter);
    match found
        .await
        .map_err(|error| FilesError::Message(error.to_string()))?
    {
        Found::Secret(secret) => Ok(Password::Stored(secret)),
        Found::Missing => Ok(Password::None),
        Found::Cancelled => Err(FilesError::Message(
            "Vault tidak dibuka, jadi sudo tidak dijalankan".to_owned(),
        )),
    }
}

/// Menjalankan `work` dengan password sudo dari vault, atau `sudo -n`; kalau server memintanya, user ditanya sekali.
async fn with_sudo<T, F: Future<Output = Result<T, SftpError>>>(
    app: &AppHandle,
    host: Uuid,
    place: &str,
    path: &str,
    work: impl Fn(Password) -> F,
) -> Result<T, FilesError> {
    match work(stored_sudo_password(app, host, path).await?).await {
        Err(SftpError::SudoPasswordNeeded) => {
            let secret = native_prompter(app)?.sudo_password(place).await;
            let secret = secret
                .ok_or_else(|| FilesError::Message("Password sudo tidak diisi".to_owned()))?;
            Ok(work(Password::Typed(secret)).await?)
        }
        result => Ok(result?),
    }
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum OpenError {
    #[error(transparent)]
    Files(#[from] FilesError),
    #[error("Bukan file teks. Pilih Unduh, atau Edit dari menu klik kanan")]
    NotText,
    #[error(
        "Jenis file ini dijalankan Windows, misalnya dengan Java, jadi tidak dibuka dari TermUL, dan isinya bukan \
         teks untuk editor. Kalau Anda memercayainya, buka dari Explorer; file di server diunduh dulu"
    )]
    Runnable,
    #[error("Tidak punya izin membaca {0}. Pilih Edit sebagai root untuk membukanya lewat sudo")]
    Unreadable(String),
    #[error("Paling banyak {MAX_EDITS} file diedit sekaligus")]
    TooMany,
    #[error("Belum ada editor. Tambahkan di Pengaturan, bagian Umum")]
    NoEditor,
    #[error("Aplikasinya gagal dibuka: {0}")]
    Launch(io::Error),
    #[error("Salinan lokal gagal dibuat: {0}")]
    Copy(io::Error),
    /// User memilih tidak membuka file besar.
    #[error("Tidak dibuka")]
    Declined,
}

impl From<SftpError> for OpenError {
    fn from(error: SftpError) -> Self {
        Self::Files(error.into())
    }
}

/// File di server yang akan dibuka.
struct Source<'a> {
    host: Uuid,
    files: &'a Files,
    server: Arc<Remote>,
    /// Lewat SFTP tanpa symlink, jadi satu file tidak diedit lewat dua path.
    remote: String,
    total: u64,
    reporter: Option<&'a Reporter>,
}

impl<'a> Source<'a> {
    async fn new(
        host: Uuid,
        files: &'a Files,
        path: &str,
        reporter: Option<&'a Reporter>,
    ) -> Result<Self, FilesError> {
        let server = files.worker().await?;
        let remote = server.file_path(path).await?;
        let version = server.version(&remote).await?;
        let version = version.ok_or_else(|| SftpError::NotFound(remote.clone()))?;
        Ok(Self {
            host,
            files,
            server,
            remote,
            total: version.size,
            reporter,
        })
    }

    /// Untuk sudo, yang hanya ada lewat SSH.
    fn sftp(&self) -> Result<Arc<Sftp>, FilesError> {
        self.server.sftp().ok_or_else(not_for_ftp)
    }

    fn report(&self, done: u64) {
        if let Some(reporter) = self.reporter {
            let total = self.total;
            reporter.sometimes(Progress::Copying { done, total });
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum How {
    /// Gambar, dokumen, dan sejenisnya dilihat; file teks diedit.
    Auto,
    Edit,
    View,
    /// Edit, dengan simpan lewat sudo.
    Root,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Opened {
    Edit,
    View,
    /// Diminta untuk diedit, tetapi user yang login tidak bisa menyimpannya.
    ReadOnly,
}

/// Membuka file server di aplikasi lokal. `None` kalau dibatalkan lewat `sftp_cancel`.
/// Program dari "Buka dengan".
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum With {
    /// Dari daftar `open_with_list`.
    Program { id: String },
    /// Dipilih user lewat dialog native.
    Other,
    /// Dari daftar editor user.
    Editor { name: String },
}

/// Program yang dipilih untuk file `path`. `None` kalau dialognya dibatalkan. Kalau `always`, dipakai lagi untuk semua file
/// berekstensi sama.
async fn choose(
    edits: &Edits,
    prompter: &NativePrompter,
    path: &str,
    with: With,
    always: bool,
) -> Result<Option<ProgramChoice>, String> {
    let extension =
        extension_of(Path::new(name(path))).ok_or("Jenis file ini tidak bisa diberi program")?;
    let choice = match with {
        With::Program { id } => {
            let asked = extension.clone();
            let listed = spawn_blocking(move || open_with::list(&asked)).await;
            let listed = listed.map_err(|error| error.to_string())?;
            let (programs, _) = listed.map_err(|error| error.to_string())?;
            let program = programs.into_iter().find(|program| program.id == id);
            let program = program.ok_or("Program itu tidak lagi terdaftar untuk jenis file ini")?;
            ProgramChoice {
                id: program.id,
                label: program.label,
            }
        }
        With::Editor { name } => {
            let editor = edits
                .editors()
                .into_iter()
                .find(|editor| editor.name == name);
            let editor = editor
                .filter(is_usable)
                .ok_or("Editor itu tidak ada atau programnya tidak ditemukan")?;
            ProgramChoice {
                id: format!("{EDITOR_PREFIX}{}", editor.name),
                label: editor.name,
            }
        }
        With::Other => {
            let Some(program) = prompter.pick_editor().await else {
                return Ok(None);
            };
            if !open_copy::is_editor(&program) || associated::is_script_host(&program) {
                return Err(
                    "Program itu tidak bisa dipakai untuk membuka file dari server".to_owned(),
                );
            }
            let label = program
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned());
            let id = program.into_os_string().into_string();
            let id = id.map_err(|_| "Lokasi programnya tidak bisa disimpan")?;
            ProgramChoice {
                label: label.unwrap_or_else(|| id.clone()),
                id,
            }
        }
    };
    if always {
        let saved = choice.clone();
        let config = Arc::clone(&edits.0.config);
        let stored = spawn_blocking(move || {
            config.update(|config| {
                config.programs.insert(extension, saved);
            })
        });
        stored
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;
    }
    Ok(Some(choice))
}

#[tauri::command]
#[expect(clippy::too_many_arguments, reason = "argumen command Tauri")]
pub async fn edit_open(
    app: AppHandle,
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    edits: State<'_, Edits>,
    prompter: State<'_, NativePrompter>,
    id: u32,
    transfer: u32,
    path: String,
    how: How,
    with: Option<With>,
    always: bool,
    on_progress: Channel<Progress>,
) -> Result<Option<Opened>, String> {
    if !is_entry(&path) {
        return Err(INVALID_PATH.to_owned());
    }
    let chosen = match with {
        Some(with) => {
            let prompter = prompter.for_window(&window);
            match choose(&edits, &prompter, &path, with, always).await? {
                Some(choice) => Some(choice),
                None => return Ok(None),
            }
        }
        None => None,
    };
    // Program yang dipilih sendiri berarti diedit, juga untuk file yang bukan teks.
    let how = if chosen.is_some() && how != How::Root {
        How::Edit
    } else {
        how
    };
    let (host, files) = sessions.tab(id)?;
    let transfer = files.begin(transfer)?;
    let reporter = Reporter::new(on_progress);
    let work = async {
        let opened = async {
            let source = Source::new(host, &files, &path, Some(&reporter)).await?;
            edits.open(&app, &source, how, chosen.as_ref()).await
        };
        // Kegagalan lokal tidak dibedakan lagi di luar sini.
        Ok(Some(opened.await))
    };
    let label = format!("{}: buka {}", files.address(), printable(&path));
    match transfer.run(work).await {
        Ok(Some(Ok(opened))) => {
            log::info!("{label}: {opened:?}");
            Ok(Some(opened))
        }
        Ok(None) | Ok(Some(Err(OpenError::Declined))) => Ok(None),
        Ok(Some(Err(error))) => {
            log::warn!("{label} gagal. {}", printable(&error.to_string()));
            Err(error.to_string())
        }
        Err(error) => Err(error.to_string()),
    }
}

/// File yang sedang diedit. `on_event` menerima semua perubahan berikutnya.
#[tauri::command]
pub fn edit_list(edits: State<'_, Edits>, on_event: Channel<EditEvent>) -> Vec<EditRow> {
    *edits.0.ui.lock().unwrap_or_else(PoisonError::into_inner) = Some(on_event);
    edits.rows()
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EditAction {
    /// Membuka salinannya lagi di editor.
    Reopen,
    /// Mengunggah perubahan yang tadi gagal.
    Upload,
    /// Melihat versi yang sekarang ada di server.
    ViewServer,
    OpenFolder,
    /// Berhenti mengedit dan menghapus salinannya.
    Finish,
}

#[tauri::command]
pub async fn edit_act(
    app: AppHandle,
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    prompter: State<'_, NativePrompter>,
    edits: State<'_, Edits>,
    edit: u32,
    action: EditAction,
) -> Result<(), String> {
    let edit = edits.get(edit)?;
    let online = || sessions.online(edit.host, &edit.address);
    let done: Result<(), OpenError> = async {
        match action {
            EditAction::Reopen => {
                if let Some(files) = online() {
                    edits.refresh(&app, &files, &edit).await?;
                }
                edits.launch(&edit.local, false, None).await
            }
            EditAction::Upload => {
                edits.sync(&app, &edit, true).await;
                Ok(())
            }
            EditAction::ViewServer => {
                let files = online().ok_or(FilesError::NotConnected)?;
                let source = Source::new(edit.host, &files, &edit.remote, None).await?;
                files
                    .until_closed(async {
                        Ok(edits.view(&app, &source, None, edit.is_root()).await)
                    })
                    .await?
            }
            EditAction::OpenFolder => {
                let directory = edit.directory.clone();
                let opened = spawn_blocking(move || folder::open(&directory)).await;
                let opened = opened.map_err(io::Error::from).and_then(|opened| opened);
                opened.map_err(OpenError::Launch)
            }
            EditAction::Finish => {
                if !edits.finish(&edit, false).await {
                    let dialogs = prompter.for_window(&window);
                    if dialogs.discard_edit(&edit.address, &edit.remote).await {
                        log::warn!("{}: perubahan dibuang user", edit.label());
                        edits.finish(&edit, true).await;
                    }
                }
                Ok(())
            }
        }
    }
    .await;
    done.map_err(|error| error.to_string())
}

#[derive(Debug, Serialize)]
pub struct EditorList {
    editors: Vec<Editor>,
    /// Editor yang dipakai kalau daftar ini kosong atau tidak ada yang cocok.
    found: Option<String>,
}

/// Hook validasi edit root yang berlaku. Hanya bisa diubah di `config.json`, karena berjalan sebagai root.
#[tauri::command(async)]
pub fn validation_hooks(edits: State<'_, Edits>) -> Vec<hooks::Hook> {
    hooks::effective(edits.0.config.load().validation_hooks.as_deref())
}

/// Daftar editor, seperti di versi Java.
#[tauri::command(async)]
pub fn editor_list(edits: State<'_, Edits>) -> EditorList {
    let found = open_copy::find_editor().map(|path| path.display().to_string());
    EditorList {
        editors: edits.editors(),
        found,
    }
}

/// Program untuk editor baru, lewat dialog native. `None` kalau dibatalkan.
#[tauri::command]
pub async fn editor_pick_program(
    window: WebviewWindow,
    prompter: State<'_, NativePrompter>,
) -> Result<Option<String>, String> {
    let Some(path) = prompter.for_window(&window).pick_editor().await else {
        return Ok(None);
    };
    if !open_copy::is_editor(&path) || associated::is_script_host(&path) {
        return Err("Program itu tidak bisa dipakai untuk membuka file dari server".to_owned());
    }
    path.into_os_string()
        .into_string()
        .map(Some)
        .map_err(|_| "Lokasi programnya tidak bisa disimpan".to_owned())
}

/// Menyimpan seluruh daftar. Program dan argumen yang baru atau berubah disetujui dulu lewat dialog native, karena isinya
/// datang dari webview dan akan dijalankan.
#[tauri::command]
pub async fn editor_save(
    window: WebviewWindow,
    prompter: State<'_, NativePrompter>,
    edits: State<'_, Edits>,
    editors: Vec<Editor>,
) -> Result<EditorList, String> {
    let editors = editors::normalize(editors).map_err(|error| error.to_string())?;
    if let Some(editor) = editors.iter().find(|editor| !is_usable(editor)) {
        return Err(format!(
            "Program untuk {} tidak bisa dipakai: {}",
            editor.name, editor.program
        ));
    }
    let current = edits.editors();
    let same = |editor: &Editor| {
        current
            .iter()
            .any(|old| old.program == editor.program && old.arguments == editor.arguments)
    };
    let new: Vec<_> = editors
        .iter()
        .filter(|editor| !same(editor))
        .cloned()
        .collect();
    if !new.is_empty() && !prompter.for_window(&window).confirm_editors(&new).await {
        return Err("Daftar editor tidak disimpan".to_owned());
    }
    let config = Arc::clone(&edits.0.config);
    let saved = editors.clone();
    let stored = spawn_blocking(move || {
        config.update(|config| {
            config.editors = saved;
            config.editor = None;
        })
    });
    stored
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    for editor in &new {
        log::info!(
            "Editor disimpan: {} ({})",
            editor.name,
            printable(&editor.program)
        );
    }
    Ok(editor_list(edits))
}

/// Ikon dari OS yang sudah diambil. Ekstensinya dari server, jadi jumlahnya dibatasi.
#[derive(Default)]
pub struct FileIcons(StdMutex<BTreeMap<String, Option<Arc<Vec<u8>>>>>);

const MAX_ICONS: usize = 512;
/// Ditampilkan 16 px, jadi tetap tajam sampai skala 200%.
const ICON_SIZE: u32 = 32;

/// Yang akan membuka file berekstensi ini: editor, atau program yang dikaitkan OS. Sama dengan [`Edits::launch`].
fn icon_source(edits: &Edits, open_with: OpenWith, extension: &str) -> Option<IconSource> {
    if let Some(choice) = edits.0.config.load().programs.get(extension) {
        if let Some(name) = choice.id.strip_prefix(EDITOR_PREFIX) {
            let editor = edits
                .editors()
                .into_iter()
                .find(|editor| editor.name == name);
            return editor
                .filter(is_usable)
                .map(|editor| IconSource::Program(PathBuf::from(editor.program)));
        }
        return Some(IconSource::Chosen(extension.to_owned(), choice.clone()));
    }
    let uses_editor = open_with == OpenWith::Editor
        || extension.is_empty()
        || associated::is_runnable(Path::new(&format!("a.{extension}")));
    if uses_editor {
        let name = if extension.is_empty() {
            "a".to_owned()
        } else {
            format!("a.{extension}")
        };
        edits
            .editor_for(&name)
            .map(|editor| IconSource::Program(PathBuf::from(editor.program)))
    } else {
        Some(IconSource::Type(extension.to_owned()))
    }
}

enum IconSource {
    Program(PathBuf),
    Type(String),
    /// Dipilih user untuk jenis file itu.
    Chosen(String, ProgramChoice),
}

impl IconSource {
    fn key(&self) -> String {
        match self {
            Self::Program(path) => format!("program:{}", path.display()),
            Self::Type(extension) => format!("type:{extension}"),
            Self::Chosen(extension, choice) => format!("chosen:{extension}:{}", choice.id),
        }
    }

    fn png(&self) -> io::Result<Option<Vec<u8>>> {
        match self {
            Self::Program(path) => file_icon::program_png(path, ICON_SIZE),
            Self::Type(extension) => file_icon::png(extension, ICON_SIZE),
            Self::Chosen(extension, choice) => program_icon(&[], extension, &choice.id),
        }
    }
}

/// Ikon program dari daftar "Buka dengan", atau dari program lain yang dipilih user.
fn program_icon(editors: &[Editor], extension: &str, id: &str) -> io::Result<Option<Vec<u8>>> {
    if let Some(name) = id.strip_prefix(EDITOR_PREFIX) {
        return match editors.iter().find(|editor| editor.name == name) {
            Some(editor) => file_icon::program_png(Path::new(&editor.program), ICON_SIZE),
            None => Ok(None),
        };
    }
    match open_with::icon(extension, id, ICON_SIZE)? {
        Some(icon) => Ok(Some(icon)),
        None if open_copy::is_editor(Path::new(id)) => {
            file_icon::program_png(Path::new(id), ICON_SIZE)
        }
        None => Ok(None),
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenWithList {
    programs: Vec<OpenWithProgram>,
    /// Nama editor dari daftar user, untuk "Edit dengan".
    editors: Vec<String>,
    /// OS tidak merekomendasikan apa pun untuk jenis ini, jadi daftarnya untuk file teks.
    text_editors: bool,
    /// Id program yang dipilih untuk jenis ini, kalau ada.
    chosen: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct OpenWithProgram {
    id: String,
    label: String,
}

/// Program untuk menu "Buka dengan", termasuk program lain yang sudah dipilih user untuk jenis ini.
#[tauri::command]
pub async fn open_with_list(
    edits: State<'_, Edits>,
    extension: String,
) -> Result<OpenWithList, String> {
    if !is_valid_key(&extension) {
        return Err("Ekstensi tidak valid".to_owned());
    }
    let edits = edits.inner().clone();
    let listed = spawn_blocking(move || {
        let chosen = edits.0.config.load().programs.get(&extension).cloned();
        let (listed, text_editors) = open_with::list(&extension)?;
        let mut programs: Vec<_> = listed
            .into_iter()
            .map(|program| OpenWithProgram {
                id: program.id,
                label: program.label,
            })
            .collect();
        let editors = edits
            .editors()
            .into_iter()
            .filter(is_usable)
            .map(|editor| editor.name)
            .collect();
        if let Some(choice) = &chosen
            && !choice.id.starts_with(EDITOR_PREFIX)
            && !programs.iter().any(|program| program.id == choice.id)
        {
            programs.push(OpenWithProgram {
                id: choice.id.clone(),
                label: choice.label.clone(),
            });
        }
        Ok::<_, io::Error>(OpenWithList {
            programs,
            editors,
            chosen: chosen.map(|choice| choice.id),
            text_editors,
        })
    });
    listed
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

/// PNG ikon program di menu "Buka dengan". Kosong kalau tidak ada.
#[tauri::command]
pub async fn open_with_icon(
    icons: State<'_, FileIcons>,
    edits: State<'_, Edits>,
    extension: String,
    id: String,
) -> Result<Response, String> {
    if !is_valid_key(&extension) {
        return Err("Ekstensi tidak valid".to_owned());
    }
    let key = format!("chosen:{extension}:{id}");
    let known = icons
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key)
        .cloned();
    let icon = match known {
        Some(icon) => icon,
        None => {
            let edits = edits.inner().clone();
            let found = spawn_blocking(move || {
                // Program lain hanya kalau memang sudah dipilih user untuk jenis ini.
                let chosen = edits
                    .0
                    .config
                    .load()
                    .programs
                    .get(&extension)
                    .is_some_and(|choice| choice.id == id);
                if chosen || id.starts_with(EDITOR_PREFIX) {
                    program_icon(&edits.editors(), &extension, &id)
                } else {
                    open_with::icon(&extension, &id, ICON_SIZE)
                }
            });
            let found = found.await.map_err(io::Error::from).and_then(|found| found);
            let icon = found.map_err(|error| error.to_string())?.map(Arc::new);
            let mut cached = icons.0.lock().unwrap_or_else(PoisonError::into_inner);
            if cached.len() < MAX_ICONS {
                cached.insert(key, icon.clone());
            }
            icon
        }
    };
    Ok(Response::new(
        icon.map(|icon| icon.to_vec()).unwrap_or_default(),
    ))
}

#[derive(Debug, Serialize)]
pub struct ProgramDefault {
    extension: String,
    label: String,
}

/// Program yang dipilih user per jenis file.
#[tauri::command(async)]
pub fn program_defaults(edits: State<'_, Edits>) -> Vec<ProgramDefault> {
    let programs = edits.0.config.load().programs;
    programs
        .into_iter()
        .map(|(extension, choice)| ProgramDefault {
            extension,
            label: choice.label,
        })
        .collect()
}

/// Jenis file ini kembali dibuka dengan bawaannya.
#[tauri::command(async)]
pub fn program_default_remove(
    edits: State<'_, Edits>,
    extension: String,
) -> Result<Vec<ProgramDefault>, String> {
    let removed = edits.0.config.update(|config| {
        config.programs.remove(&extension);
    });
    removed.map_err(|error| error.to_string())?;
    Ok(program_defaults(edits))
}

/// PNG ikon program yang akan membuka file berekstensi `extension`, sama dengan klik dua kali di panel file. Kosong
/// kalau tidak ada. `extension` kosong untuk file tanpa ekstensi. `open_with` dari UI, yang menyimpan pengaturan sedikit
/// tertunda; ini hanya menentukan gambar, bukan program yang dijalankan.
#[tauri::command]
pub async fn file_icon(
    icons: State<'_, FileIcons>,
    edits: State<'_, Edits>,
    extension: String,
    open_with: OpenWith,
) -> Result<Response, String> {
    if !extension.is_empty() && !file_icon::is_valid_extension(&extension) {
        return Err("Ekstensi tidak valid".to_owned());
    }
    let edits = edits.inner().clone();
    let source = spawn_blocking(move || icon_source(&edits, open_with, &extension)).await;
    let Some(source) = source.map_err(|error| error.to_string())? else {
        return Ok(Response::new(Vec::new()));
    };
    let key = source.key();
    let known = icons
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key)
        .cloned();
    let icon = match known {
        Some(icon) => icon,
        None => {
            let found = spawn_blocking(move || source.png()).await;
            let found = found.map_err(io::Error::from).and_then(|found| found);
            let icon = found.map_err(|error| error.to_string())?.map(Arc::new);
            let mut cached = icons.0.lock().unwrap_or_else(PoisonError::into_inner);
            if cached.len() < MAX_ICONS {
                cached.insert(key, icon.clone());
            }
            icon
        }
    };
    Ok(Response::new(
        icon.map(|icon| icon.to_vec()).unwrap_or_default(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy(edits: &Path, id: &str, content: &str, synced: &str) -> PathBuf {
        let directory = edits.join(id);
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("app.conf"), content).unwrap();
        let record = serde_json::json!({
            "host": Uuid::nil(), "address": "dev@db", "remote": "/etc/app.conf", "synced": synced_as(synced),
        });
        fs::write(record_file(&directory), record.to_string()).unwrap();
        directory
    }

    fn synced_as(content: &str) -> Synced {
        Synced::new(None, content.as_bytes())
    }

    #[test]
    fn hanya_perubahan_yang_belum_terunggah_dipertahankan() {
        let dir = tempfile::tempdir().unwrap();
        let edits = dir.path();
        let same = copy(edits, "salinan-a", "isi", "isi");
        let changed = copy(edits, "salinan-b", "isi baru", "isi");
        let closed = copy(edits, "salinan-c", "", "isi");
        fs::remove_file(closed.join("app.conf")).unwrap();
        let unfinished = edits.join("salinan-d");
        fs::create_dir(&unfinished).unwrap();
        let unknown = copy(edits, "salinan-e", "isi", "isi");
        fs::write(record_file(&unknown), "{").unwrap();

        let pending = sweep(edits);

        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].0, changed);
        assert_eq!(pending[0].1.remote, "/etc/app.conf");
        assert!(changed.join("app.conf").exists() && record_file(&changed).exists());
        for removed in [same, closed, unfinished] {
            assert!(!removed.exists() && !record_file(&removed).exists());
        }
        assert!(unknown.join("app.conf").exists());
        assert!(sweep(&edits.join("belum-ada")).is_empty());
    }

    #[test]
    fn file_besar_ditanyakan_setiap_simpan_kecuali_diminta_sendiri() {
        let large = edit::LARGE_SIZE + 1;
        assert!(asks_large(large, false));
        assert!(!asks_large(large, true));
        assert!(!asks_large(edit::LARGE_SIZE, false));
    }

    #[test]
    fn salinan_read_only_juga_terhapus() {
        let dir = tempfile::tempdir().unwrap();
        let view = dir.path().join("salinan");
        fs::create_dir(&view).unwrap();
        let file = view.join("a.png");
        fs::write(&file, "x").unwrap();
        let mut permissions = fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&file, permissions).unwrap();
        remove_copy(&view).unwrap();
        assert!(!view.exists());
    }
}
