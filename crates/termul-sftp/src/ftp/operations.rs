//! Operasi file lewat satu koneksi FTP. Path selalu absolut, jadi folder kerja server (`CWD`) boleh berpindah. Isi folder
//! dibaca dari `MLSD` kalau server mendukungnya, kalau tidak dari `LIST`, dan keduanya dibatasi jumlah dan panjangnya.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::Ordering;
use std::time::{Duration, UNIX_EPOCH};

use suppaftp::list::{File as Listed, ListParser, PosixPexQuery};
use suppaftp::{FtpError, Status};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

use super::{COMMAND_TIMEOUT, Ftp, Guard, command};
use crate::copy::Found;
use crate::download::{Fetch, Job as DownloadJob, Output, Plan, local_error, run_download};
use crate::manage::{new_path, require_entry};
use crate::upload::{
    Expected, Job as UploadJob, Put, Source, UploadPlan, read_chunk, read_error, run_upload,
    sibling,
};
use crate::{
    Entry, Kind, Listing, MAX_DEPTH, MAX_ENTRIES, MAX_ITEMS, MAX_LINKS, SftpError, Summary,
    Version, owner_and_group, paths,
};

/// Baris isi folder yang lebih panjang dari ini bukan baris yang wajar.
const MAX_LINE: u64 = 8 * 1024;
const BUFFER: usize = 64 * 1024;
/// Untuk menghapus file sementara setelah gagal atau dibatalkan.
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(5);

impl Ftp {
    /// Koneksi yang pernah putus atau macet tidak dipakai lagi, supaya jawaban yang tertunda tidak tertukar.
    async fn lock(&self) -> Result<Guard<'_>, SftpError> {
        if self.broken.load(Ordering::Relaxed) {
            return Err(SftpError::Closed);
        }
        Ok(self.stream.lock().await)
    }

    fn note<T>(&self, result: Result<T, SftpError>) -> Result<T, SftpError> {
        if matches!(result, Err(SftpError::Closed | SftpError::TimedOut)) {
            self.broken.store(true, Ordering::Relaxed);
        }
        result
    }

    /// Path absolut tanpa `.`, `..`, dan `//`. Path relatif dihitung dari folder awal setelah login. Gagal kalau bukan
    /// folder yang bisa dibuka.
    pub async fn canonicalize(&self, path: &str) -> Result<String, SftpError> {
        let path = self.file_path(path);
        let mut stream = self.lock().await?;
        self.note(enter(&mut stream, &path).await)?;
        Ok(path)
    }

    /// Seperti [`Ftp::canonicalize`], tanpa memeriksa apa pun di server. Symlink tidak bisa diikuti lewat FTP, jadi
    /// path-nya hanya dirapikan.
    pub fn file_path(&self, path: &str) -> String {
        if path.starts_with('/') {
            normalize(path)
        } else {
            normalize(&paths::join_text(&self.home, path))
        }
    }

    /// Isi folder tanpa `.` dan `..`, sesuai urutan server.
    pub async fn list(&self, directory: &str) -> Result<Listing, SftpError> {
        let mut stream = self.lock().await?;
        let listed = self.list_in(&mut stream, directory).await;
        self.note(listed)
    }

    /// `None` kalau tidak ada.
    pub async fn version(&self, path: &str) -> Result<Option<Version>, SftpError> {
        let mut stream = self.lock().await?;
        let found = self.version_in(&mut stream, path).await;
        self.note(found)
    }

    /// Menyiapkan download `sources` (path absolut) ke folder `target`. Symlink di dalam folder dilewati, karena tujuannya
    /// tidak terlihat lewat FTP dan bisa berputar.
    pub async fn plan_download(
        &self,
        sources: &[String],
        target: &Path,
    ) -> Result<Plan, SftpError> {
        let mut stream = self.lock().await?;
        let planned = self.plan_in(&mut stream, sources, target).await;
        self.note(planned)
    }

    pub async fn download(
        &self,
        plan: Plan,
        overwrite: bool,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Summary, SftpError> {
        run_download(self, plan, overwrite, progress).await
    }

    /// File atau folder tujuan yang sudah ada di server.
    pub async fn existing(&self, plan: &UploadPlan) -> Result<Vec<String>, SftpError> {
        self.existing_paths(&plan.roots).await
    }

    pub(crate) async fn existing_paths(&self, paths: &[String]) -> Result<Vec<String>, SftpError> {
        let mut stream = self.lock().await?;
        let mut existing = Vec::new();
        for path in paths {
            if self.note(self.stat_in(&mut stream, path).await)?.is_some() {
                existing.push(path.clone());
            }
        }
        Ok(existing)
    }

    /// Seperti upload SFTP: isi ditulis ke file sementara lalu di-rename. Pemilik file tidak bisa diperiksa lewat FTP, dan
    /// mode file lama hanya dipertahankan kalau server mendukung `SITE CHMOD`.
    pub async fn upload(
        &self,
        plan: UploadPlan,
        overwrite: bool,
        cancelled: &CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Summary, SftpError> {
        run_upload(self, plan, overwrite, cancelled, progress).await
    }

    /// `path` untuk disalin ke server lain: jenis, ukuran, dan mode-nya. Symlink yang dipilih diikuti kalau menuju folder;
    /// selain itu dianggap file.
    pub(crate) async fn stat_followed(&self, path: &str) -> Result<Found, SftpError> {
        let mut stream = self.lock().await?;
        let found = async {
            let entry = self.stat_in(&mut stream, path).await?;
            let entry = entry.ok_or_else(|| SftpError::NotFound(path.to_owned()))?;
            let kind = match (entry.kind, entry.link) {
                (_, true) if enter(&mut stream, path).await.is_ok() => Kind::Directory,
                (_, true) => Kind::File,
                (kind, false) => kind,
            };
            Ok(Found {
                kind,
                size: entry.size,
                mode: entry.mode,
            })
        };
        self.note(found.await)
    }

    /// Mengunduh satu file ke path lokal tertentu, dan menimpa yang sudah ada. Hasilnya versi sebelum dibaca, seperti
    /// [`crate::Sftp::download_to`].
    pub async fn download_to(
        &self,
        remote: &str,
        local: &Path,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Version, SftpError> {
        let version = self.version(remote).await?;
        let version = version.ok_or_else(|| SftpError::NotFound(remote.to_owned()))?;
        let job = DownloadJob {
            remote: remote.as_bytes().to_vec(),
            local: local.to_owned(),
            size: version.size,
        };
        self.fetch_file(&job, true, progress).await?;
        Ok(version)
    }

    /// Seperti [`crate::Sftp::upload_content`]: kalau `expected` sudah bukan versi yang ada di server, hasilnya
    /// [`SftpError::Changed`] dan tidak ada yang ditimpa.
    pub(crate) async fn upload_content(
        &self,
        mut content: &[u8],
        local: &Path,
        remote: &str,
        expected: Option<Version>,
        cancelled: &CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Version, SftpError> {
        let job = UploadJob {
            local: local.to_owned(),
            remote: remote.to_owned(),
            mode: None,
        };
        let expected = expected.map_or(Expected::Nothing, Expected::Only);
        match self
            .put_file(&mut content, &job, expected, cancelled, progress)
            .await
        {
            Err(SftpError::Exists(path)) => Err(SftpError::Changed(path)),
            result => result,
        }
    }

    /// Seperti [`crate::Sftp::require_replaceable`], sebisanya lewat FTP: harus file biasa, dan folder-nya menerima file
    /// sementara untuk upload. Pemilik file tidak bisa diperiksa (ADR 0018). Folder yang menolak file baru menghasilkan
    /// [`SftpError::Denied`].
    pub async fn require_replaceable(&self, path: &str) -> Result<(), SftpError> {
        let mut stream = self.lock().await?;
        let checked = async {
            match self.stat_in(&mut stream, path).await? {
                None => return Err(SftpError::NotFound(path.to_owned())),
                Some(entry) if entry.kind != Kind::File || entry.link => {
                    return Err(SftpError::NotAFile(path.to_owned()));
                }
                Some(_) => {}
            }
            let temp = String::from_utf8_lossy(&sibling(path.as_bytes(), "tmp")).into_owned();
            let mut empty: &[u8] = &[];
            match timeout(COMMAND_TIMEOUT, stream.put_file(temp.as_str(), &mut empty)).await {
                Err(_) => return Err(SftpError::TimedOut),
                Ok(Err(FtpError::UnexpectedResponse(response)))
                    if is_refused(response.status.code()) =>
                {
                    return Err(SftpError::Denied(path.to_owned()));
                }
                Ok(Err(error)) => return Err(super::file_error(error, path)),
                Ok(Ok(_)) => {}
            }
            command(stream.rm(temp.as_str()), path).await
        };
        self.note(checked.await)
    }

    pub async fn make_directory(&self, directory: &str, name: &str) -> Result<(), SftpError> {
        let path = new_path(directory, name)?;
        let mut stream = self.lock().await?;
        let made = async {
            self.require_free(&mut stream, &path).await?;
            command(stream.mkdir(path.as_str()), &path).await
        };
        self.note(made.await)
    }

    /// Mengganti nama di folder yang sama. Tidak pernah menimpa.
    pub async fn rename(&self, path: &str, name: &str) -> Result<(), SftpError> {
        require_entry(path)?;
        let target = new_path(paths::parent(path), name)?;
        let mut stream = self.lock().await?;
        let renamed = async {
            self.require_free(&mut stream, &target).await?;
            command(stream.rename(path, target.as_str()), path).await
        };
        self.note(renamed.await)
    }

    /// Lewat `SITE CHMOD`, yang tidak didukung semua server.
    pub async fn set_mode(&self, path: &str, mode: u32) -> Result<(), SftpError> {
        require_entry(path)?;
        let mut stream = self.lock().await?;
        let changed = command(
            stream.site(format!("CHMOD {:o} {path}", mode & 0o7777)),
            path,
        );
        self.note(changed.await.map(drop))
    }

    /// Menghapus file, symlink, atau folder beserta isinya. Symlink tidak pernah diikuti. Berhenti di kegagalan pertama.
    pub async fn delete(
        &self,
        sources: &[String],
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<u64, SftpError> {
        for path in sources {
            require_entry(path)?;
        }
        let mut stream = self.lock().await?;
        let mut done = 0;
        for path in sources {
            let deleted = async {
                let found = self.stat_in(&mut stream, path).await?;
                match found {
                    None => Err(SftpError::NotFound(path.clone())),
                    Some(entry) if entry.kind == Kind::Directory && !entry.link => {
                        self.delete_tree(&mut stream, path, &mut done, progress)
                            .await
                    }
                    Some(_) => {
                        command(stream.rm(path.as_str()), path).await?;
                        done += 1;
                        progress(done);
                        Ok(())
                    }
                }
            };
            self.note(deleted.await)?;
        }
        Ok(done)
    }

    async fn delete_tree(
        &self,
        stream: &mut Guard<'_>,
        root: &str,
        done: &mut u64,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<(), SftpError> {
        // (path, kedalaman, isinya sudah dihapus)
        let mut pending = vec![(root.to_owned(), 0, false)];
        while let Some((path, depth, emptied)) = pending.pop() {
            if emptied {
                command(stream.rmdir(path.as_str()), &path).await?;
                *done += 1;
                progress(*done);
                continue;
            }
            if depth > MAX_DEPTH {
                return Err(SftpError::TooLarge(path));
            }
            let listing = self.list_in(stream, &path).await?;
            if listing.truncated {
                return Err(SftpError::TooLarge(path));
            }
            pending.push((path.clone(), depth, true));
            for entry in listing.entries {
                let child = paths::join_text(&path, &entry.name);
                if entry.kind == Kind::Directory && !entry.link {
                    pending.push((child, depth + 1, false));
                } else {
                    command(stream.rm(child.as_str()), &child).await?;
                    *done += 1;
                    progress(*done);
                }
            }
        }
        Ok(())
    }

    async fn require_free(&self, stream: &mut Guard<'_>, path: &str) -> Result<(), SftpError> {
        match self.stat_in(stream, path).await? {
            Some(_) => Err(SftpError::Exists(path.to_owned())),
            None => Ok(()),
        }
    }

    async fn list_in(&self, stream: &mut Guard<'_>, directory: &str) -> Result<Listing, SftpError> {
        enter(stream, directory).await?;
        let (lines, truncated) = if self.machine_listing {
            read_lines(stream, "MLSD", directory).await?
        } else {
            match read_lines(stream, "LIST -a", directory).await {
                // Server yang menganggap `-a` sebagai nama file.
                Err(SftpError::Failed(_)) => read_lines(stream, "LIST", directory).await?,
                result => result?,
            }
        };
        let mut entries: Vec<_> = lines
            .iter()
            .filter_map(|line| parse(line, self.machine_listing))
            .collect();
        // Jenis tujuan symlink tidak terlihat lewat FTP; yang bisa dibuka sebagai folder dianggap folder.
        let links: Vec<_> = (0..entries.len())
            .filter(|index| entries[*index].link)
            .take(MAX_LINKS)
            .collect();
        for index in links {
            let path = paths::join_text(directory, &entries[index].name);
            entries[index].kind = match enter(stream, &path).await {
                Ok(()) => Kind::Directory,
                Err(SftpError::NotFound(_)) => Kind::File,
                Err(error) => return Err(error),
            };
        }
        Ok(Listing { entries, truncated })
    }

    /// Keterangan entri itu sendiri, bukan tujuan symlink-nya. `None` kalau tidak ada.
    async fn stat_in(
        &self,
        stream: &mut Guard<'_>,
        path: &str,
    ) -> Result<Option<Entry>, SftpError> {
        if self.machine_listing {
            return match timeout(COMMAND_TIMEOUT, stream.mlst(Some(path))).await {
                Err(_) => Err(SftpError::TimedOut),
                Ok(Ok(line)) => Ok(parse_stat(&line, paths::name(path))),
                Ok(Err(FtpError::UnexpectedResponse(_))) => Ok(None),
                Ok(Err(error)) => Err(super::file_error(error, path)),
            };
        }
        let name = paths::name(path);
        match self.list_in(stream, paths::parent(path)).await {
            Ok(listing) => Ok(listing.entries.into_iter().find(|entry| entry.name == name)),
            Err(SftpError::NotFound(_)) => Ok(None),
            Err(error) => Err(error),
        }
    }

    async fn version_in(
        &self,
        stream: &mut Guard<'_>,
        path: &str,
    ) -> Result<Option<Version>, SftpError> {
        let Some(entry) = self.stat_in(stream, path).await? else {
            return Ok(None);
        };
        if entry.kind != Kind::File {
            return Err(SftpError::NotAFile(path.to_owned()));
        }
        let modified = if self.machine_listing {
            entry.modified
        } else {
            // `LIST` hanya teliti sampai menit, atau hanya tanggal.
            let asked = stream.custom_command(format!("MDTM {path}"), &[Status::File]);
            match timeout(COMMAND_TIMEOUT, asked).await {
                Err(_) => return Err(SftpError::TimedOut),
                Ok(Ok(response)) => mdtm(&String::from_utf8_lossy(&response.body)),
                Ok(Err(_)) => entry.modified,
            }
        };
        Ok(Some(Version {
            size: entry.size,
            modified,
        }))
    }

    async fn plan_in(
        &self,
        stream: &mut Guard<'_>,
        sources: &[String],
        target: &Path,
    ) -> Result<Plan, SftpError> {
        let mut plan = Plan::default();
        let mut names = HashSet::new();
        for source in sources {
            let name = paths::local_name(paths::name(source))
                .filter(|name| names.insert(name.to_lowercase()))
                .ok_or_else(|| SftpError::LocalName(source.clone()))?;
            let local = target.join(name);
            let found = self.stat_in(stream, source).await?;
            let found = found.ok_or_else(|| SftpError::NotFound(source.clone()))?;
            let is_directory = match (found.kind, found.link) {
                (Kind::Directory, false) => true,
                // Symlink yang dipilih langsung diikuti.
                (_, true) => enter(stream, source).await.is_ok(),
                _ => false,
            };
            if is_directory {
                self.plan_tree(stream, &mut plan, source.clone(), local.clone())
                    .await?;
            } else if found.kind == Kind::File || found.link {
                plan.add(source.clone().into_bytes(), local.clone(), found.size);
            } else {
                return Err(SftpError::Failed(source.clone()));
            }
            plan.roots.push(local);
        }
        Ok(plan)
    }

    async fn plan_tree(
        &self,
        stream: &mut Guard<'_>,
        plan: &mut Plan,
        remote: String,
        local: PathBuf,
    ) -> Result<(), SftpError> {
        let mut pending = vec![(remote, local, 0)];
        while let Some((remote, local, depth)) = pending.pop() {
            let entries = match self.list_in(stream, &remote).await {
                Ok(listing) if !listing.truncated && depth <= MAX_DEPTH => listing.entries,
                Ok(_) => return Err(SftpError::TooLarge(remote)),
                Err(error) if depth > 0 && error.is_about_one_entry() => {
                    plan.skipped.push(remote);
                    continue;
                }
                Err(error) => return Err(error),
            };
            plan.directories.push(local.clone());
            // Windows tidak membedakan huruf besar dan kecil, jadi `a` dan `A` akan saling menimpa.
            let mut names = HashSet::new();
            for entry in entries {
                let path = paths::join_text(&remote, &entry.name);
                let target = paths::local_name(&entry.name)
                    .filter(|name| names.insert(name.to_lowercase()))
                    .map(|name| local.join(name));
                match (target, entry.kind, entry.link) {
                    (Some(target), Kind::File, false) => {
                        plan.add(path.into_bytes(), target, entry.size);
                    }
                    (Some(target), Kind::Directory, false) => {
                        pending.push((path, target, depth + 1))
                    }
                    _ => plan.skipped.push(path),
                }
                if plan.len() + pending.len() > MAX_ITEMS {
                    return Err(SftpError::TooLarge(remote));
                }
            }
        }
        Ok(())
    }

    async fn fetch_file(
        &self,
        job: &DownloadJob,
        overwrite: bool,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<u64, SftpError> {
        let label = String::from_utf8_lossy(&job.remote).into_owned();
        let (temp, mut output) = Output::create(&job.local).await?;
        let failed = |error| local_error(&job.local, error);
        let done = self
            .read_file(&label, &mut output, &failed, progress)
            .await?;
        Output::finish(temp, output, &job.local, overwrite).await?;
        Ok(done)
    }

    /// Isi `remote` ke `output`. Kegagalan menulis ke `output` menjadi `failed`, dan koneksi ini tidak dipakai lagi:
    /// transfer yang ditinggalkan di tengah jalan meninggalkan jawaban server yang belum dibaca.
    pub(crate) async fn read_file(
        &self,
        remote: &str,
        output: &mut (dyn AsyncWrite + Send + Unpin),
        failed: &(dyn Fn(std::io::Error) -> SftpError + Sync),
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<u64, SftpError> {
        let mut stream = self.lock().await?;
        let copied = async {
            let mut transfer = command(stream.retr_as_stream(remote), remote).await?;
            let mut buffer = vec![0; BUFFER];
            let mut done = 0;
            loop {
                let read = timeout(COMMAND_TIMEOUT, transfer.read(&mut buffer)).await;
                let read = read
                    .map_err(|_| SftpError::TimedOut)?
                    .map_err(|_| SftpError::Closed)?;
                if read == 0 {
                    break;
                }
                if let Err(error) = output.write_all(&buffer[..read]).await {
                    self.broken.store(true, Ordering::Relaxed);
                    return Err(failed(error));
                }
                done += read as u64;
                progress(done);
            }
            command(transfer.finish(), remote).await?;
            output.flush().await.map_err(failed)?;
            Ok(done)
        };
        self.note(copied.await)
    }

    async fn put_file(
        &self,
        source: Source<'_>,
        job: &UploadJob,
        expected: Expected,
        cancelled: &CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Version, SftpError> {
        let label = job.remote.as_str();
        let mut stream = self.lock().await?;
        let existing = self.note(self.stat_in(&mut stream, label).await)?;
        match (expected, &existing) {
            (Expected::Nothing, Some(_)) => return Err(SftpError::Exists(label.to_owned())),
            (Expected::Only(version), _) => {
                let now = self.note(self.version_in(&mut stream, label).await)?;
                if now != Some(version) {
                    return Err(SftpError::Changed(label.to_owned()));
                }
            }
            _ => {}
        }
        if existing
            .as_ref()
            .is_some_and(|entry| entry.kind != Kind::File || entry.link)
        {
            return Err(SftpError::NotAFile(label.to_owned()));
        }

        let temp = String::from_utf8_lossy(&sibling(label.as_bytes(), "tmp")).into_owned();
        let written = async {
            let mut transfer = command(stream.put_with_stream(temp.as_str()), label).await?;
            let mut done = 0;
            loop {
                if cancelled.is_cancelled() {
                    let _ = timeout(CLEANUP_TIMEOUT, stream.abort(transfer)).await;
                    return Err(SftpError::Cancelled);
                }
                let chunk = read_chunk(source)
                    .await
                    .map_err(|error| read_error(&job.local, error))?;
                if chunk.is_empty() {
                    break;
                }
                let sent = timeout(COMMAND_TIMEOUT, transfer.write_all(&chunk)).await;
                sent.map_err(|_| SftpError::TimedOut)?
                    .map_err(|_| SftpError::Closed)?;
                done += chunk.len() as u64;
                progress(done);
            }
            // Sebagian server baru melaporkan disk penuh di sini.
            command(transfer.finish(), label).await?;
            Ok(done)
        };
        let result = match written.await {
            Ok(done) => {
                let mode = existing.as_ref().and_then(|entry| entry.mode).or(job.mode);
                if let Some(mode) = mode {
                    // Server tanpa SITE CHMOD tetap bisa dipakai; file barunya memakai mode bawaan server.
                    let _ = command(stream.site(format!("CHMOD {mode:o} {temp}")), label).await;
                }
                self.replace(&mut stream, &temp, label, existing.is_some())
                    .await
                    .map(|()| done)
            }
            Err(error) => Err(error),
        };
        match result {
            Ok(done) => {
                let version = self.version_in(&mut stream, label).await.ok().flatten();
                Ok(version.unwrap_or(Version {
                    size: done,
                    modified: None,
                }))
            }
            Err(error) => {
                if !self.broken.load(Ordering::Relaxed)
                    && !matches!(error, SftpError::Closed | SftpError::TimedOut)
                {
                    let _ = timeout(CLEANUP_TIMEOUT, stream.rm(temp.as_str())).await;
                }
                self.note(Err(error))
            }
        }
    }

    /// Kalau server menolak rename yang menimpa, file lama disisihkan dulu, bukan dihapus, supaya selalu ada satu salinan
    /// yang utuh.
    async fn replace(
        &self,
        stream: &mut Guard<'_>,
        temp: &str,
        target: &str,
        existed: bool,
    ) -> Result<(), SftpError> {
        if command(stream.rename(temp, target), target).await.is_ok() {
            return Ok(());
        }
        if !existed {
            return match self.stat_in(stream, target).await {
                Ok(Some(_)) => Err(SftpError::Exists(target.to_owned())),
                _ => Err(SftpError::Failed(target.to_owned())),
            };
        }
        let aside = String::from_utf8_lossy(&sibling(target.as_bytes(), "lama")).into_owned();
        command(stream.rename(target, aside.as_str()), target).await?;
        if command(stream.rename(temp, target), target).await.is_err() {
            return Err(
                match command(stream.rename(aside.as_str(), target), target).await {
                    Ok(()) => SftpError::Failed(target.to_owned()),
                    Err(_) => SftpError::LeftAside {
                        path: target.to_owned(),
                        aside,
                    },
                },
            );
        }
        let _ = command(stream.rm(aside.as_str()), target).await;
        Ok(())
    }

    async fn make_missing_directory(&self, path: &str) -> Result<(), SftpError> {
        let mut stream = self.lock().await?;
        let made = async {
            if command(stream.mkdir(path), path).await.is_ok() {
                return Ok(());
            }
            match self.stat_in(&mut stream, path).await? {
                Some(entry) if entry.kind == Kind::Directory => Ok(()),
                Some(_) => Err(SftpError::Exists(path.to_owned())),
                None => Err(SftpError::Failed(path.to_owned())),
            }
        };
        self.note(made.await)
    }
}

impl Fetch for Ftp {
    fn fetch(
        &self,
        job: &DownloadJob,
        overwrite: bool,
        progress: &(dyn Fn(u64) + Sync),
    ) -> impl Future<Output = Result<u64, SftpError>> + Send {
        self.fetch_file(job, overwrite, progress)
    }
}

impl Put for Ftp {
    fn ensure_directory(&self, path: &str) -> impl Future<Output = Result<(), SftpError>> + Send {
        self.make_missing_directory(path)
    }

    fn put(
        &self,
        source: Source<'_>,
        job: &UploadJob,
        expected: Expected,
        cancelled: &CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> impl Future<Output = Result<Version, SftpError>> + Send {
        self.put_file(source, job, expected, cancelled, progress)
    }
}

/// Masuk ke folder. Gagal berarti tidak ada atau bukan folder.
async fn enter(stream: &mut Guard<'_>, directory: &str) -> Result<(), SftpError> {
    match timeout(COMMAND_TIMEOUT, stream.cwd(directory)).await {
        Err(_) => Err(SftpError::TimedOut),
        Ok(Ok(())) => Ok(()),
        Ok(Err(FtpError::UnexpectedResponse(_))) => Err(SftpError::NotFound(directory.to_owned())),
        Ok(Err(error)) => Err(super::file_error(error, directory)),
    }
}

/// Baris dari kanal data, paling banyak [`MAX_ENTRIES`]. `true` kalau masih ada sisanya.
async fn read_lines(
    stream: &mut Guard<'_>,
    request: &str,
    label: &str,
) -> Result<(Vec<String>, bool), SftpError> {
    let opened = stream.custom_data_command(request, &[Status::AboutToSend, Status::AlreadyOpen]);
    let (_, transfer) = command(opened, label).await?;
    let mut reader = BufReader::new(transfer);
    let (mut lines, mut truncated) = (Vec::new(), false);
    loop {
        let mut line = Vec::new();
        let mut limited = (&mut reader).take(MAX_LINE);
        let reading = limited.read_until(b'\n', &mut line);
        let read = timeout(COMMAND_TIMEOUT, reading).await;
        if read
            .map_err(|_| SftpError::TimedOut)?
            .map_err(|_| SftpError::Closed)?
            == 0
        {
            break;
        }
        if lines.len() >= MAX_ENTRIES {
            truncated = true;
            break;
        }
        let text = String::from_utf8_lossy(&line);
        let text = text.trim_end_matches(['\r', '\n']);
        if !text.is_empty() {
            lines.push(text.to_owned());
        }
    }
    let transfer = reader.into_inner();
    if truncated {
        let _ = timeout(CLEANUP_TIMEOUT, stream.abort(transfer)).await;
    } else {
        command(transfer.finish(), label).await?;
    }
    Ok((lines, truncated))
}

/// Satu baris `MLSD`/`MLST` atau `LIST`. `None` untuk `.`, `..`, folder itu sendiri, dan baris yang tidak dikenal.
fn parse(line: &str, machine: bool) -> Option<Entry> {
    let file = if machine {
        let facts = line.trim_start().to_lowercase();
        if facts.contains("type=cdir") || facts.contains("type=pdir") {
            return None;
        }
        ListParser::parse_mlst(line).ok()?
    } else {
        // Baris jumlah blok dari `ls -l`.
        if line.starts_with("total ") {
            return None;
        }
        Listed::from_str(line).ok()?
    };
    let name = file.name();
    if matches!(name, "" | "." | "..") || name.contains('/') {
        return None;
    }
    let ids = |id: Option<u32>| id.map(|id| id.to_string()).unwrap_or_default();
    let (owner, group) = (!machine)
        .then(|| owner_and_group(line))
        .flatten()
        .unwrap_or_else(|| (ids(file.uid()), ids(file.gid())));
    let has_mode = if machine {
        line.to_lowercase().contains("unix.mode=")
    } else {
        is_posix_listing(line)
    };
    let modified = file.modified().duration_since(UNIX_EPOCH).ok();
    Some(Entry {
        name: name.to_owned(),
        kind: if file.is_directory() {
            Kind::Directory
        } else if file.is_file() {
            Kind::File
        } else {
            Kind::Other
        },
        link: file.is_symlink(),
        size: file.size() as u64,
        modified: modified
            .and_then(|modified| u32::try_from(modified.as_secs()).ok())
            .filter(|seconds| *seconds > 0),
        mode: has_mode.then(|| mode(&file)),
        owner,
        group,
    })
}

/// Jawaban `MLST` untuk `name`. Berbeda dengan `MLSD`, pathname-nya biasanya path lengkap (`/folder/file`), dan folder
/// yang ditanyakan bisa ditandai `cdir`. Pathname dari server diganti `name` supaya baris itu terbaca seperti `MLSD`.
fn parse_stat(line: &str, name: &str) -> Option<Entry> {
    let facts = line.split_once("; ").map_or("", |(facts, _)| facts);
    let facts: Vec<String> = facts
        .split(';')
        .filter(|fact| !fact.is_empty())
        .map(|fact| match fact.split_once('=') {
            Some((key, value))
                if key.eq_ignore_ascii_case("type")
                    && ["cdir", "pdir"]
                        .iter()
                        .any(|own| value.eq_ignore_ascii_case(own)) =>
            {
                "type=dir".to_owned()
            }
            _ => fact.to_owned(),
        })
        .collect();
    let line = if facts.is_empty() {
        format!(" {name}")
    } else {
        format!("{}; {name}", facts.join(";"))
    };
    parse(&line, true)
}

/// Baris `ls -l`: jenis lalu sembilan huruf izin.
fn is_posix_listing(line: &str) -> bool {
    let mut characters = line.chars();
    characters
        .next()
        .is_some_and(|kind| "-dlbcps".contains(kind))
        && characters.take(9).all(|c| "rwxsStT-".contains(c))
}

fn mode(file: &Listed) -> u32 {
    let mut mode = 0;
    for (shift, who) in [
        (6, PosixPexQuery::Owner),
        (3, PosixPexQuery::Group),
        (0, PosixPexQuery::Others),
    ] {
        for (bit, allowed) in [
            (4, file.can_read(who)),
            (2, file.can_write(who)),
            (1, file.can_execute(who)),
        ] {
            if allowed {
                mode |= bit << shift;
            }
        }
    }
    mode
}

/// Jawaban `MDTM`, misalnya `213 20240115083005`, dalam UTC.
fn mdtm(reply: &str) -> Option<u32> {
    let digits = reply.trim().strip_prefix("213")?.trim();
    let digits = digits.get(..14)?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let number = |range: std::ops::Range<usize>| digits[range].parse::<i64>().ok();
    let (year, month, day) = (number(0..4)?, number(4..6)?, number(6..8)?);
    let (hour, minute, second) = (number(8..10)?, number(10..12)?, number(12..14)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let seconds = days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second;
    u32::try_from(seconds).ok()
}

/// Hari sejak 1970-01-01 untuk tanggal kalender Gregorian (algoritma Howard Hinnant).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Jawaban server yang menolak membuat file: tanpa izin (550, 553), atau perlu akun/login lain (530, 532).
fn is_refused(code: u32) -> bool {
    matches!(code, 530 | 532 | 550 | 553)
}

/// `/a/./b/../c//` menjadi `/a/c`.
fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    format!("/{}", parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_dirapikan_tanpa_keluar_dari_root() {
        assert_eq!(normalize("/a/./b/../c//d/"), "/a/c/d");
        assert_eq!(normalize("/../.."), "/");
        assert_eq!(normalize("/"), "/");
    }

    #[test]
    fn baris_list_unix_dibaca_beserta_pemilik_dan_izin() {
        let line = "-rw-r--r--    1 web      www          1234 Jan 15 08:30 index.html";
        let entry = parse(line, false).unwrap_or_else(|| panic!("harus terbaca"));
        assert_eq!(
            (entry.name.as_str(), entry.kind, entry.size),
            ("index.html", Kind::File, 1234)
        );
        assert_eq!(
            (entry.owner.as_str(), entry.group.as_str(), entry.mode),
            ("web", "www", Some(0o644))
        );

        let link = parse(
            "lrwxrwxrwx 1 web www 9 Jan 15 08:30 public -> /srv/site",
            false,
        );
        let link = link.unwrap_or_else(|| panic!("harus terbaca"));
        assert_eq!((link.name.as_str(), link.link), ("public", true));
        for skipped in ["total 12", "drwxr-xr-x 2 web www 4096 Jan 15 08:30 .", ""] {
            assert!(parse(skipped, false).is_none(), "{skipped}");
        }
    }

    #[test]
    fn baris_mlsd_dibaca_dan_folder_itu_sendiri_dilewati() {
        let line = "type=file;size=42;modify=20240115083005;UNIX.mode=0640; laporan.csv";
        let entry = parse(line, true).unwrap_or_else(|| panic!("harus terbaca"));
        assert_eq!(
            (entry.name.as_str(), entry.size, entry.mode),
            ("laporan.csv", 42, Some(0o640))
        );
        assert_eq!(entry.modified, Some(1_705_307_405));
        assert!(parse("type=cdir;modify=20240115083005; /srv", true).is_none());
        assert!(parse("type=pdir;modify=20240115083005; ..", true).is_none());
    }

    #[test]
    fn jawaban_mlst_dengan_path_lengkap_tetap_terbaca() {
        // Seperti jawaban Pure-FTPd dan ProFTPD; vsftpd tidak punya MLST.
        let line =
            "type=file;size=61851;modify=20261216001900;UNIX.mode=0644; /multibiller/LIST-PDAM.txt";
        let entry = parse_stat(line, "LIST-PDAM.txt").unwrap_or_else(|| panic!("harus terbaca"));
        assert_eq!(
            (entry.name.as_str(), entry.kind, entry.size, entry.mode),
            ("LIST-PDAM.txt", Kind::File, 61_851, Some(0o644))
        );
        let folder = parse_stat(
            "type=cdir;modify=20261216001900; /multibiller",
            "multibiller",
        );
        let folder = folder.unwrap_or_else(|| panic!("harus terbaca"));
        assert_eq!(
            (folder.name.as_str(), folder.kind),
            ("multibiller", Kind::Directory)
        );
        let named = parse_stat("Type=File;Size=3; laporan.csv", "laporan.csv");
        assert_eq!(named.map(|entry| entry.size), Some(3));
    }

    #[test]
    fn hanya_penolakan_izin_yang_menjadi_lihat_saja() {
        assert!([530, 532, 550, 553].into_iter().all(is_refused));
        // Disk penuh atau server sibuk bukan soal izin.
        assert!(![421, 450, 451, 452, 552].into_iter().any(is_refused));
    }

    #[test]
    fn waktu_mdtm_dalam_utc() {
        assert_eq!(mdtm("213 20240115083005"), Some(1_705_307_405));
        assert_eq!(mdtm("213 19700101000000.123"), Some(0));
        assert_eq!(mdtm("550 tidak ada"), None);
        assert_eq!(mdtm("213 2024011508"), None);
        assert_eq!(mdtm("213 20241315083005"), None);
    }
}
