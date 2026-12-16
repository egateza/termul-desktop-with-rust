//! Upload file dan folder. Isinya ditulis ke file sementara di folder tujuan lalu di-rename, jadi file lama di server tetap
//! utuh kalau gagal, dibatalkan, atau koneksinya putus.
//!
//! Berbeda dengan download, membatalkan harus lewat [`CancellationToken`]: file sementaranya ada di server, jadi
//! menghapusnya butuh koneksi. Men-drop future-nya meninggalkan file itu.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use std::{fs, io};

use futures_util::{TryStreamExt, stream::FuturesOrdered};
use russh_sftp::client::error::Error as ProtocolError;
use russh_sftp::protocol::{FileAttributes, OpenFlags, StatusCode};
use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::task::spawn_blocking;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{CHUNK, MAX_DEPTH, MAX_ITEMS, Sftp, SftpError, Summary, Version, paths};

/// Potongan yang dikirim tanpa menunggu jawaban. Ini juga batas isi file yang ditahan di memori: 1 MB.
const WRITES_AT_ONCE: usize = 32;
/// Sama dengan batas Linux.
const MAX_LINK_HOPS: usize = 40;
/// Koneksi yang macet tidak boleh menahan pembatalan.
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(5);
/// File sementara untuk menimpa file lama hanya bisa dibaca pemiliknya, sampai mode file lama dipasang.
const PRIVATE: u32 = 0o600;

pub(crate) struct Job {
    /// Untuk pesan kalau sumbernya gagal dibaca. Pada salin antar-server, path di server sumber.
    pub(crate) local: PathBuf,
    pub(crate) remote: String,
    /// Mode untuk file baru. Tanpa ini, file baru memakai mode bawaan server; file lama selalu mempertahankan modenya.
    pub(crate) mode: Option<u32>,
}

pub(crate) type Source<'a> = &'a mut (dyn AsyncRead + Send + Unpin);

/// Mengirim satu file ke server. Bagian yang sama untuk SFTP dan FTP ada di [`run_upload`].
pub(crate) trait Put: Sync {
    /// Folder `path` ada setelahnya, baru atau sudah ada.
    fn ensure_directory(&self, path: &str) -> impl Future<Output = Result<(), SftpError>> + Send;

    fn put(
        &self,
        source: Source<'_>,
        job: &Job,
        expected: Expected,
        cancelled: &CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> impl Future<Output = Result<Version, SftpError>> + Send;
}

/// Yang boleh diganti di tujuan.
#[derive(Clone, Copy)]
pub(crate) enum Expected {
    Anything,
    /// Tujuannya belum ada.
    Nothing,
    /// Hanya versi ini, yang sudah dilihat user.
    Only(Version),
}

/// Yang akan diunggah. Isi folder lokal dibaca dulu, supaya jumlah byte-nya diketahui sejak awal.
#[derive(Default)]
pub struct UploadPlan {
    /// File atau folder di tingkat teratas.
    pub(crate) roots: Vec<String>,
    /// Induk selalu sebelum isinya.
    directories: Vec<String>,
    files: Vec<Job>,
    skipped: Vec<String>,
    bytes: u64,
}

/// Path lokal yang tidak boleh diunggah, misalnya folder data aplikasi atau `~/.ssh`.
pub type Protected = Arc<dyn Fn(&Path) -> bool + Send + Sync>;

impl UploadPlan {
    /// Menyiapkan upload `sources` ke folder `directory` di server. Symlink yang dipilih langsung diikuti. Di dalam
    /// folder, symlink dan junction dilewati: tujuannya bisa di luar folder yang dipilih user. Sumber yang `protected`
    /// ditolak; isi folder yang `protected` dilewati.
    pub async fn read(
        sources: Vec<PathBuf>,
        directory: String,
        protected: Protected,
    ) -> Result<Self, SftpError> {
        let failed = |error| read_error(Path::new(""), io::Error::from(error));
        spawn_blocking(move || Self::read_blocking(&sources, &directory, &*protected))
            .await
            .map_err(failed)?
    }

    fn read_blocking(
        sources: &[PathBuf],
        directory: &str,
        protected: &(dyn Fn(&Path) -> bool + Send + Sync),
    ) -> Result<Self, SftpError> {
        let mut plan = Self::default();
        let mut names = HashSet::new();
        for source in sources {
            if protected(source) {
                return Err(SftpError::Protected(source.display().to_string()));
            }
            let name = source.file_name().and_then(|name| name.to_str());
            let name = name
                .filter(|name| paths::is_new_name(name) && names.insert(*name))
                .ok_or_else(|| SftpError::RemoteName(source.display().to_string()))?;
            let remote = paths::join_text(directory, name);
            let found = fs::metadata(source).map_err(|error| read_error(source, error))?;
            if found.is_dir() {
                plan.read_tree(source.clone(), remote.clone(), protected)?;
            } else if found.is_file() {
                plan.add(source.clone(), remote.clone(), found.len());
            } else {
                return Err(SftpError::NotAFile(source.display().to_string()));
            }
            plan.roots.push(remote);
        }
        Ok(plan)
    }

    fn read_tree(
        &mut self,
        local: PathBuf,
        remote: String,
        protected: &(dyn Fn(&Path) -> bool + Send + Sync),
    ) -> Result<(), SftpError> {
        let mut pending = vec![(local, remote, 0)];
        while let Some((local, remote, depth)) = pending.pop() {
            let too_large = || SftpError::TooLarge(local.display().to_string());
            if depth > MAX_DEPTH {
                return Err(too_large());
            }
            let entries = match fs::read_dir(&local) {
                Ok(entries) => entries,
                Err(_) if depth > 0 => {
                    self.skipped.push(local.display().to_string());
                    continue;
                }
                Err(error) => return Err(read_error(&local, error)),
            };
            self.directories.push(remote.clone());
            for entry in entries {
                let entry = entry.map_err(|error| read_error(&local, error))?;
                let path = entry.path();
                let name = entry.file_name();
                let target = name
                    .to_str()
                    .filter(|name| paths::is_new_name(name))
                    .map(|name| paths::join_text(&remote, name));
                // Keterangan symlink itu sendiri, bukan tujuannya.
                match (target, entry.metadata()) {
                    _ if protected(&path) => self.skipped.push(path.display().to_string()),
                    (Some(target), Ok(found)) if found.is_dir() => {
                        pending.push((path, target, depth + 1));
                    }
                    (Some(target), Ok(found)) if found.is_file() => {
                        self.add(path, target, found.len());
                    }
                    _ => self.skipped.push(path.display().to_string()),
                }
                let count = self.files.len() + self.directories.len() + self.skipped.len();
                if count + pending.len() > MAX_ITEMS {
                    return Err(too_large());
                }
            }
        }
        Ok(())
    }

    fn add(&mut self, local: PathBuf, remote: String, size: u64) {
        self.bytes = self.bytes.saturating_add(size);
        self.files.push(Job {
            local,
            remote,
            mode: None,
        });
    }

    pub fn bytes(&self) -> u64 {
        self.bytes
    }
}

/// File yang benar-benar ditulis, setelah symlink diikuti.
struct Destination {
    path: Vec<u8>,
    /// `None` kalau belum ada.
    existing: Option<FileAttributes>,
}

impl Sftp {
    /// File atau folder tujuan yang sudah ada di server.
    pub async fn existing(&self, plan: &UploadPlan) -> Result<Vec<String>, SftpError> {
        self.existing_paths(&plan.roots).await
    }

    pub(crate) async fn existing_paths(&self, paths: &[String]) -> Result<Vec<String>, SftpError> {
        let mut existing = Vec::new();
        for path in paths {
            if self.find(path.as_bytes()).await?.is_some() {
                existing.push(path.clone());
            }
        }
        Ok(existing)
    }

    /// `overwrite` hanya boleh `true` setelah user menyetujui [`Sftp::existing`]. `progress` menerima jumlah byte yang
    /// sudah diterima server. Kalau `cancelled`, hasilnya [`SftpError::Cancelled`].
    pub async fn upload(
        &self,
        plan: UploadPlan,
        overwrite: bool,
        cancelled: &CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Summary, SftpError> {
        run_upload(self, plan, overwrite, cancelled, progress).await
    }

    /// Mengganti isi `remote` dengan `content`, yang dibaca dari `local`. Kalau `expected` sudah bukan versi yang ada di
    /// server, hasilnya [`SftpError::Changed`] dan tidak ada yang ditimpa. `None` berarti file-nya sudah tidak ada.
    pub(crate) async fn upload_content(
        &self,
        mut content: &[u8],
        local: &Path,
        remote: &str,
        expected: Option<Version>,
        cancelled: &CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Version, SftpError> {
        let job = Job {
            local: local.to_owned(),
            remote: remote.to_owned(),
            mode: None,
        };
        let expected = expected.map_or(Expected::Nothing, Expected::Only);
        let uploaded = self.upload_file(&mut content, &job, expected, cancelled, progress);
        match uploaded.await {
            Err(SftpError::Exists(path)) => Err(SftpError::Changed(path)),
            result => result,
        }
    }

    /// Memastikan file ini bisa diganti tanpa mengubah pemiliknya, dengan cara yang sama seperti upload, supaya user tidak
    /// baru tahu setelah selesai mengedit. Untuk itu dibuat file sementara kosong, yang langsung dihapus.
    pub async fn require_replaceable(&self, path: &str) -> Result<(), SftpError> {
        let failed = |error| SftpError::new(error, path);
        let target = self.destination(path).await?;
        let Some(existing) = target.existing else {
            return Err(SftpError::NotFound(path.to_owned()));
        };
        if !existing.is_regular() {
            return Err(SftpError::NotAFile(path.to_owned()));
        }
        self.require_writable(&target.path, path).await?;
        let temp = sibling(&target.path, "tmp");
        let flags = OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE;
        let opened = self.0.open(&temp, flags, private()).await;
        let handle = opened.map_err(failed)?.handle;
        let handle: &[u8] = handle.as_ref();
        let kept = self.keep_owner(handle, &existing, path).await;
        let _ = self.0.close(handle.to_vec()).await;
        self.0.remove(&temp).await.map_err(failed)?;
        kept
    }

    async fn make_missing_directory(&self, path: &str) -> Result<(), SftpError> {
        let made = self.0.mkdir(path, FileAttributes::empty()).await;
        let Err(error) = made else { return Ok(()) };
        // Kode kegagalannya sama untuk "sudah ada" dan sebab lain, jadi diperiksa.
        match self.0.stat(path).await {
            Ok(found) if found.attrs.is_dir() => Ok(()),
            Ok(_) => Err(SftpError::Exists(path.to_owned())),
            Err(_) => Err(SftpError::new(error, path)),
        }
    }

    async fn upload_file(
        &self,
        source: Source<'_>,
        job: &Job,
        expected: Expected,
        cancelled: &CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Version, SftpError> {
        let label = job.remote.as_str();
        let failed = |error| SftpError::new(error, label);
        let target = self.destination(label).await?;
        check(expected, target.existing.as_ref(), label)?;
        if let Some(existing) = &target.existing {
            if !existing.is_regular() {
                return Err(SftpError::NotAFile(label.to_owned()));
            }
            self.require_writable(&target.path, label).await?;
        }

        let temp = sibling(&target.path, "tmp");
        let attributes = match target.existing {
            Some(_) => private(),
            None => FileAttributes::empty(),
        };
        let flags = OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE;
        let opened = self.0.open(&temp, flags, attributes).await;
        let handle = opened.map_err(failed)?.handle;
        let handle: &[u8] = handle.as_ref();

        let existing = target.existing.as_ref();
        let written = tokio::select! {
            biased;
            () = cancelled.cancelled() => Err(SftpError::Cancelled),
            written = self.write(handle, source, job, existing, progress) => written,
        };
        // Sebagian server baru melaporkan disk penuh di sini.
        let closing = self.0.close(handle.to_vec());
        let closed = match timeout(CLEANUP_TIMEOUT, closing).await {
            Ok(closed) => closed.map(drop).map_err(failed),
            Err(_) => Err(SftpError::TimedOut),
        };
        let result = match written.and_then(|version| closed.map(|()| version)) {
            Ok(version) => self
                .replace(&temp, &target, expected, label)
                .await
                .map(|()| version),
            Err(error) => Err(error),
        };
        if result.is_err() {
            // Kalau koneksinya sudah putus, tidak ada yang bisa dilakukan lagi.
            let _ = timeout(CLEANUP_TIMEOUT, self.0.remove(&temp)).await;
        }
        result
    }

    /// Menulis isi file, lalu menyamakan pemilik dan mode-nya dengan file lama.
    async fn write(
        &self,
        handle: &[u8],
        source: Source<'_>,
        job: &Job,
        existing: Option<&FileAttributes>,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Version, SftpError> {
        let label = job.remote.as_str();
        let failed = |error| SftpError::new(error, label);
        if let Some(existing) = existing {
            // Diperiksa sebelum mengirim isinya, supaya file besar tidak ditolak di akhir.
            self.keep_owner(handle, existing, label).await?;
        }

        // Banyak potongan dikirim sekaligus. Tanpa itu, kecepatannya dibatasi satu potongan per perjalanan ke server.
        let mut writes = FuturesOrdered::new();
        let (mut sent, mut done, mut ended) = (0, 0, false);
        loop {
            while !ended && writes.len() < WRITES_AT_ONCE {
                let chunk = read_chunk(source).await;
                let chunk = chunk.map_err(|error| read_error(&job.local, error))?;
                ended = chunk.is_empty();
                if !ended {
                    let offset = sent;
                    sent += chunk.len() as u64;
                    writes.push_back(self.write_chunk(handle, offset, chunk, label));
                }
            }
            let Some(length) = writes.try_next().await? else {
                break;
            };
            done += length;
            progress(done);
        }

        let mode = existing
            .and_then(|existing| existing.permissions)
            .or(job.mode);
        if let Some(mode) = mode {
            let attributes = FileAttributes {
                permissions: Some(mode & 0o7777),
                ..FileAttributes::empty()
            };
            let changed = self.0.fsetstat(handle.to_vec(), attributes).await;
            changed.map_err(failed)?;
        }
        let saved = self.0.fstat(handle.to_vec()).await.map_err(failed)?;
        if saved.attrs.size != Some(done) {
            return Err(SftpError::Failed(label.to_owned()));
        }
        Ok(Version::of(&saved.attrs))
    }

    async fn write_chunk(
        &self,
        handle: &[u8],
        offset: u64,
        chunk: Vec<u8>,
        label: &str,
    ) -> Result<u64, SftpError> {
        let length = chunk.len() as u64;
        let written = self.0.write(handle.to_vec(), offset, chunk).await;
        written
            .map(|_| length)
            .map_err(|error| SftpError::new(error, label))
    }

    /// File sementara dibuat user yang login. Kalau file lama milik user lain, menggantinya akan mengubah pemiliknya, dan
    /// itu hanya boleh lewat sudo. Grup yang berbeda masih bisa disamakan kalau user ini anggotanya; tanpa itu, service
    /// yang membaca file lewat grup kehilangan akses.
    async fn keep_owner(
        &self,
        handle: &[u8],
        existing: &FileAttributes,
        label: &str,
    ) -> Result<(), SftpError> {
        let created = self.0.fstat(handle.to_vec()).await;
        let created = created.map_err(|error| SftpError::new(error, label))?.attrs;
        if created.uid != existing.uid {
            return Err(SftpError::OwnerWouldChange(label.to_owned()));
        }
        if created.gid == existing.gid {
            return Ok(());
        }
        let attributes = FileAttributes {
            uid: existing.uid,
            gid: existing.gid,
            ..FileAttributes::empty()
        };
        match self.0.fsetstat(handle.to_vec(), attributes).await {
            Ok(_) => Ok(()),
            Err(ProtocolError::Status(_)) => Err(SftpError::OwnerWouldChange(label.to_owned())),
            Err(error) => Err(SftpError::new(error, label)),
        }
    }

    async fn replace(
        &self,
        temp: &[u8],
        target: &Destination,
        expected: Expected,
        label: &str,
    ) -> Result<(), SftpError> {
        let failed = |error| SftpError::new(error, label);
        let path = &target.path;
        if let Expected::Only(_) = expected {
            // Mengirim isinya bisa lama, jadi diperiksa lagi tepat sebelum mengganti.
            check(expected, self.find(path).await?.as_ref(), label)?;
        }
        if target.existing.is_none() {
            // Rename biasa gagal kalau file-nya muncul di tengah jalan.
            let renamed = self.0.rename(temp, path).await;
            return match renamed {
                Ok(_) => Ok(()),
                Err(ProtocolError::Status(_)) if matches!(self.find(path).await, Ok(Some(_))) => {
                    Err(SftpError::Exists(label.to_owned()))
                }
                Err(error) => Err(failed(error)),
            };
        }
        if self.1.posix_rename {
            return self
                .0
                .posix_rename(temp, path)
                .await
                .map(drop)
                .map_err(failed);
        }
        // Tanpa ekstensi itu, rename tidak bisa menimpa. File lama disisihkan dulu, bukan dihapus, supaya selalu ada satu
        // salinan yang utuh.
        let aside = sibling(path, "lama");
        self.0.rename(path, &aside).await.map_err(failed)?;
        if let Err(error) = self.0.rename(temp, path).await {
            let restored = self.0.rename(&aside, path).await;
            return Err(match restored {
                Ok(_) => failed(error),
                Err(_) => SftpError::LeftAside {
                    path: label.to_owned(),
                    aside: String::from_utf8_lossy(&aside).into_owned(),
                },
            });
        }
        let _ = self.0.remove(&aside).await;
        Ok(())
    }

    /// Dibuka tanpa mengubah isinya, supaya server memeriksa izin termasuk grup dan ACL. Rename sendiri hanya butuh izin di
    /// foldernya, jadi tanpa ini file read-only pun tertimpa.
    async fn require_writable(&self, path: &[u8], label: &str) -> Result<(), SftpError> {
        let opened = self
            .0
            .open(path, OpenFlags::WRITE, FileAttributes::empty())
            .await;
        match opened {
            Ok(opened) => {
                let _ = self.0.close(opened.handle).await;
                Ok(())
            }
            // Program yang sedang berjalan tidak bisa dibuka untuk ditulis, tetapi aman diganti lewat rename.
            Err(ProtocolError::Status(status)) if status.status_code == StatusCode::Failure => {
                Ok(())
            }
            Err(error) => Err(SftpError::new(error, label)),
        }
    }

    /// Rename di path symlink akan mengganti link-nya dengan file biasa, jadi yang ditulis adalah tujuannya.
    async fn destination(&self, path: &str) -> Result<Destination, SftpError> {
        let mut current = path.as_bytes().to_vec();
        for _ in 0..MAX_LINK_HOPS {
            let existing = self.find(&current).await?;
            if !existing.as_ref().is_some_and(FileAttributes::is_symlink) {
                return Ok(Destination {
                    path: current,
                    existing,
                });
            }
            let link = self.0.readlink(&current).await;
            let link = link.map_err(|error| SftpError::new(error, path))?;
            let Some(link) = link.files.into_iter().next() else {
                break;
            };
            let link: &[u8] = link.filename.as_ref();
            current = if link.starts_with(b"/") {
                link.to_vec()
            } else {
                paths::join(directory_of(&current), link)
            };
        }
        Err(SftpError::Failed(path.to_owned()))
    }

    /// Keterangan file itu sendiri, bukan tujuan symlink-nya. `None` kalau tidak ada.
    async fn find(&self, path: &[u8]) -> Result<Option<FileAttributes>, SftpError> {
        match self.0.lstat(path).await {
            Ok(found) => Ok(Some(found.attrs)),
            Err(ProtocolError::Status(status)) if status.status_code == StatusCode::NoSuchFile => {
                Ok(None)
            }
            Err(error) => Err(SftpError::new(error, &String::from_utf8_lossy(path))),
        }
    }
}

impl Put for Sftp {
    fn ensure_directory(&self, path: &str) -> impl Future<Output = Result<(), SftpError>> + Send {
        self.make_missing_directory(path)
    }

    fn put(
        &self,
        source: Source<'_>,
        job: &Job,
        expected: Expected,
        cancelled: &CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> impl Future<Output = Result<Version, SftpError>> + Send {
        self.upload_file(source, job, expected, cancelled, progress)
    }
}

/// Membuat folder, lalu mengirim file satu per satu.
pub(crate) async fn run_upload(
    target: &impl Put,
    plan: UploadPlan,
    overwrite: bool,
    cancelled: &CancellationToken,
    progress: &(dyn Fn(u64) + Sync),
) -> Result<Summary, SftpError> {
    let send = FromDisk { target, cancelled };
    let UploadPlan {
        directories,
        files,
        skipped,
        ..
    } = plan;
    run_jobs(
        target,
        &directories,
        &files,
        skipped,
        overwrite,
        cancelled,
        progress,
        &send,
    )
    .await
}

/// Mengirim satu file untuk [`run_jobs`].
pub(crate) trait Deliver<J>: Sync {
    fn deliver(
        &self,
        job: &J,
        expected: Expected,
        progress: &(dyn Fn(u64) + Sync),
    ) -> impl Future<Output = Result<Version, SftpError>> + Send;
}

struct FromDisk<'a, T> {
    target: &'a T,
    cancelled: &'a CancellationToken,
}

impl<T: Put> Deliver<Job> for FromDisk<'_, T> {
    async fn deliver(
        &self,
        job: &Job,
        expected: Expected,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Version, SftpError> {
        // Dibuka sebelum apa pun dibuat di server.
        let mut source = File::open(&job.local)
            .await
            .map_err(|error| read_error(&job.local, error))?;
        self.target
            .put(&mut source, job, expected, self.cancelled, progress)
            .await
    }
}

/// Bagian yang sama untuk upload dan salin antar-server: folder dibuat dulu, lalu `send` mengirim file satu per satu.
/// Kalau ada lebih dari satu file, yang gagal karena dirinya sendiri dilewati.
#[expect(
    clippy::too_many_arguments,
    reason = "satu runner untuk dua jenis sumber"
)]
pub(crate) async fn run_jobs<J>(
    target: &impl Put,
    directories: &[String],
    jobs: &[J],
    skipped: Vec<String>,
    overwrite: bool,
    cancelled: &CancellationToken,
    progress: &(dyn Fn(u64) + Sync),
    send: &impl Deliver<J>,
) -> Result<Summary, SftpError> {
    for directory in directories {
        if cancelled.is_cancelled() {
            return Err(SftpError::Cancelled);
        }
        target.ensure_directory(directory).await?;
    }
    let expected = if overwrite {
        Expected::Anything
    } else {
        Expected::Nothing
    };
    let only_one = jobs.len() == 1 && directories.is_empty();
    let mut summary = Summary {
        files: 0,
        bytes: 0,
        skipped,
    };
    for job in jobs {
        if cancelled.is_cancelled() {
            return Err(SftpError::Cancelled);
        }
        let before = summary.bytes;
        let report = |done| progress(before + done);
        match send.deliver(job, expected, &report).await {
            Ok(version) => {
                summary.files += 1;
                summary.bytes += version.size;
            }
            Err(error) if !only_one && error.is_about_one_entry() => {
                summary.skipped.push(error.to_string());
            }
            Err(error) => return Err(error),
        }
    }
    Ok(summary)
}

fn check(
    expected: Expected,
    existing: Option<&FileAttributes>,
    label: &str,
) -> Result<(), SftpError> {
    match (expected, existing) {
        (Expected::Nothing, Some(_)) => Err(SftpError::Exists(label.to_owned())),
        (Expected::Only(version), found) if found.map(Version::of) != Some(version) => {
            Err(SftpError::Changed(label.to_owned()))
        }
        _ => Ok(()),
    }
}

fn private() -> FileAttributes {
    FileAttributes {
        permissions: Some(PRIVATE),
        ..FileAttributes::empty()
    }
}

/// Kosong di akhir file.
pub(crate) async fn read_chunk(source: Source<'_>) -> io::Result<Vec<u8>> {
    let mut chunk = Vec::with_capacity(CHUNK as usize);
    let mut limited = source.take(u64::from(CHUNK));
    limited.read_to_end(&mut chunk).await?;
    Ok(chunk)
}

fn directory_of(path: &[u8]) -> &[u8] {
    match path.iter().rposition(|byte| *byte == b'/') {
        None | Some(0) => b"/",
        Some(end) => &path[..end],
    }
}

/// Di folder yang sama, supaya rename-nya tidak menyalin. Nama aslinya tidak dipakai karena bisa terlalu panjang.
pub(crate) fn sibling(path: &[u8], extension: &str) -> Vec<u8> {
    let name = format!(".termul-{}.{extension}", Uuid::new_v4().simple());
    paths::join(directory_of(path), name)
}

pub(crate) fn read_error(path: &Path, source: io::Error) -> SftpError {
    SftpError::LocalRead {
        path: path.to_owned(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nothing() -> Protected {
        Arc::new(|_| false)
    }

    #[tokio::test]
    async fn folder_yang_dilindungi_tidak_ikut() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        fs::create_dir_all(home.join(".ssh")).unwrap();
        fs::write(home.join(".ssh/id_ed25519"), "palsu").unwrap();
        fs::write(home.join("catatan.txt"), "boleh").unwrap();
        let ssh = home.join(".ssh");
        let blocked = ssh.clone();
        let protected: Protected = Arc::new(move |path: &Path| path.starts_with(&blocked));

        let plan = UploadPlan::read(vec![home], "/srv".to_owned(), Arc::clone(&protected));
        let plan = plan.await.unwrap();
        let files: Vec<_> = plan.files.iter().map(|job| job.remote.as_str()).collect();
        assert_eq!(files, ["/srv/home/catatan.txt"]);
        assert_eq!(plan.skipped, [ssh.display().to_string()]);

        let key = vec![ssh.join("id_ed25519")];
        let refused = UploadPlan::read(key, "/srv".to_owned(), protected).await;
        assert!(matches!(refused, Err(SftpError::Protected(_))));
    }

    #[tokio::test]
    async fn isi_folder_lokal_dibaca_lengkap() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("app");
        fs::create_dir_all(app.join("sub/kosong")).unwrap();
        fs::write(app.join("a.txt"), "12345").unwrap();
        fs::write(app.join("sub/b"), "123").unwrap();
        let single = dir.path().join("satu");
        fs::write(&single, "1").unwrap();

        let plan = UploadPlan::read(vec![app, single], "/srv".to_owned(), nothing());
        let mut plan = plan.await.unwrap();

        assert_eq!(plan.bytes(), 9);
        assert_eq!(plan.roots, ["/srv/app", "/srv/satu"]);
        assert_eq!(
            plan.directories,
            ["/srv/app", "/srv/app/sub", "/srv/app/sub/kosong"]
        );
        plan.files.sort_by(|a, b| a.remote.cmp(&b.remote));
        let files: Vec<_> = plan.files.iter().map(|job| job.remote.as_str()).collect();
        assert_eq!(files, ["/srv/app/a.txt", "/srv/app/sub/b", "/srv/satu"]);
        assert!(plan.skipped.is_empty());
    }

    /// Symlink di folder hasil ekstrak arsip bisa menunjuk private key user.
    #[tokio::test]
    async fn symlink_di_dalam_folder_tidak_ikut() {
        let dir = tempfile::tempdir().unwrap();
        let (app, secret) = (dir.path().join("app"), dir.path().join("rahasia"));
        fs::create_dir(&app).unwrap();
        fs::create_dir(&secret).unwrap();
        fs::write(secret.join("key"), "palsu").unwrap();
        let link = app.join("tautan");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&secret, &link).unwrap();
        // Junction bisa dibuat tanpa hak khusus, berbeda dengan symlink.
        #[cfg(windows)]
        assert!(
            std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .args([&link, &secret])
                .output()
                .unwrap()
                .status
                .success()
        );

        let plan = UploadPlan::read(vec![app], "/".to_owned(), nothing())
            .await
            .unwrap();

        assert_eq!(plan.directories, ["/app"]);
        assert!(plan.files.is_empty());
        assert_eq!(plan.skipped, [link.display().to_string()]);
    }

    #[tokio::test]
    async fn sumber_yang_tidak_jelas_ditolak() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a", "b"] {
            fs::create_dir(dir.path().join(name)).unwrap();
            fs::write(dir.path().join(name).join("sama"), name).unwrap();
        }
        let read = |sources| UploadPlan::read(sources, "/srv".to_owned(), nothing());

        let twins = vec![dir.path().join("a/sama"), dir.path().join("b/sama")];
        assert!(matches!(read(twins).await, Err(SftpError::RemoteName(_))));
        let root = dir.path().ancestors().last().unwrap().to_owned();
        assert!(matches!(
            read(vec![root]).await,
            Err(SftpError::RemoteName(_))
        ));
        assert!(matches!(
            read(vec![dir.path().join("hilang")]).await,
            Err(SftpError::LocalRead { .. })
        ));
    }

    #[test]
    fn file_sementara_di_folder_tujuan() {
        let temp = sibling(b"/srv/a", "tmp");
        assert!(temp.starts_with(b"/srv/.termul-") && temp.ends_with(b".tmp"));
        assert_ne!(temp, sibling(b"/srv/a", "tmp"));
        assert!(sibling(b"/a", "tmp").starts_with(b"/.termul-"));
    }
}
