//! Download file dan folder. Isinya ditulis ke file sementara di folder tujuan lalu di-rename, jadi file lama tetap utuh
//! kalau gagal atau dibatalkan. Men-drop future-nya membatalkan, dan file sementaranya ikut terhapus.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

use futures_util::{StreamExt, TryStreamExt, stream};
use russh_sftp::client::error::Error as ProtocolError;
use russh_sftp::protocol::{FileAttributes, OpenFlags, StatusCode};
use tempfile::NamedTempFile;
use tokio::fs::File;
use tokio::io::{AsyncWrite, AsyncWriteExt, BufWriter};
use tokio::task::spawn_blocking;

use crate::{CHUNK, Kind, MAX_DEPTH, MAX_ITEMS, Sftp, SftpError, Summary, Version, paths};

/// Permintaan baca yang dikirim tanpa menunggu jawaban. Hasil kalinya sama dengan window channel SSH (1 MB).
const READS_AT_ONCE: usize = 32;
const WRITE_BUFFER: usize = 256 * 1024;

pub(crate) struct Job {
    pub(crate) remote: Vec<u8>,
    pub(crate) local: PathBuf,
    pub(crate) size: u64,
}

/// Menyalin satu file dari server. Bagian yang sama untuk SFTP dan FTP ada di [`run_download`].
pub(crate) trait Fetch: Sync {
    /// Jumlah byte yang tersalin.
    fn fetch(
        &self,
        job: &Job,
        overwrite: bool,
        progress: &(dyn Fn(u64) + Sync),
    ) -> impl Future<Output = Result<u64, SftpError>> + Send;
}

/// Yang akan diunduh. Isi folder dibaca dulu, supaya jumlah byte-nya diketahui sejak awal.
#[derive(Default)]
pub struct Plan {
    /// File atau folder di tingkat teratas.
    pub(crate) roots: Vec<PathBuf>,
    /// Induk selalu sebelum isinya.
    pub(crate) directories: Vec<PathBuf>,
    pub(crate) files: Vec<Job>,
    pub(crate) skipped: Vec<String>,
    bytes: u64,
}

impl Plan {
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// File atau folder tujuan yang sudah ada.
    pub async fn existing(&self) -> Vec<PathBuf> {
        let mut existing = Vec::new();
        for path in &self.roots {
            // Kalau tidak bisa dipastikan, anggap ada supaya user ditanya dulu.
            if tokio::fs::symlink_metadata(path)
                .await
                .map_or_else(|error| error.kind() != io::ErrorKind::NotFound, |_| true)
            {
                existing.push(path.clone());
            }
        }
        existing
    }

    pub(crate) fn add(&mut self, remote: Vec<u8>, local: PathBuf, size: u64) {
        self.bytes = self.bytes.saturating_add(size);
        self.files.push(Job {
            remote,
            local,
            size,
        });
    }

    pub(crate) fn len(&self) -> usize {
        self.files.len() + self.directories.len() + self.skipped.len()
    }
}

impl Sftp {
    /// Menyiapkan download `sources` (path absolut) ke folder `target`. Symlink yang dipilih langsung diikuti. Di dalam
    /// folder, symlink ke folder dilewati karena bisa berputar.
    pub async fn plan_download(
        &self,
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
            let found = self.0.stat(source.as_str()).await;
            let attributes = found.map_err(|error| SftpError::new(error, source))?.attrs;
            let remote = source.clone().into_bytes();
            match Kind::of(&attributes) {
                Kind::File => plan.add(remote, local.clone(), attributes.len()),
                Kind::Directory => self.plan_tree(&mut plan, remote, local.clone()).await?,
                Kind::Other => return Err(SftpError::Failed(source.clone())),
            }
            plan.roots.push(local);
        }
        Ok(plan)
    }

    async fn plan_tree(
        &self,
        plan: &mut Plan,
        remote: Vec<u8>,
        local: PathBuf,
    ) -> Result<(), SftpError> {
        let mut pending = vec![(remote, local, 0)];
        while let Some((remote, local, depth)) = pending.pop() {
            let label = || String::from_utf8_lossy(&remote).into_owned();
            let files = match self.read_directory(&remote).await {
                Ok((files, false)) if depth <= MAX_DEPTH => files,
                Ok(_) => return Err(SftpError::TooLarge(label())),
                Err(error) if depth > 0 && error.is_about_one_entry() => {
                    plan.skipped.push(label());
                    continue;
                }
                Err(error) => return Err(error),
            };
            plan.directories.push(local.clone());
            // Windows tidak membedakan huruf besar dan kecil, jadi `a` dan `A` akan saling menimpa.
            let mut names = HashSet::new();
            for file in files {
                let path = paths::join(&remote, &file.filename);
                let name = file.filename.to_string_lossy();
                let target = paths::local_name(&name)
                    .filter(|name| names.insert(name.to_lowercase()))
                    .map(|name| local.join(name));
                let attributes = if file.attrs.is_symlink() {
                    // Tujuan yang bukan file biasa dilewati, termasuk yang hilang.
                    match self.0.stat(&path).await {
                        Ok(found) if found.attrs.is_regular() => found.attrs,
                        _ => FileAttributes::empty(),
                    }
                } else {
                    file.attrs
                };
                match (target, Kind::of(&attributes)) {
                    (Some(target), Kind::File) => plan.add(path, target, attributes.len()),
                    (Some(target), Kind::Directory) => pending.push((path, target, depth + 1)),
                    _ => plan
                        .skipped
                        .push(String::from_utf8_lossy(&path).into_owned()),
                }
                if plan.len() + pending.len() > MAX_ITEMS {
                    return Err(SftpError::TooLarge(label()));
                }
            }
        }
        Ok(())
    }

    /// `overwrite` hanya boleh `true` setelah user menyetujui [`Plan::existing`]. `progress` menerima jumlah byte yang
    /// sudah selesai.
    pub async fn download(
        &self,
        plan: Plan,
        overwrite: bool,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Summary, SftpError> {
        run_download(self, plan, overwrite, progress).await
    }

    /// Mengunduh satu file ke path lokal tertentu, dan menimpa yang sudah ada. Hasilnya versi sebelum dibaca: kalau
    /// file-nya berubah di tengah jalan, pemeriksaan berikutnya menganggapnya sudah berubah.
    pub async fn download_to(
        &self,
        remote: &str,
        local: &Path,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Version, SftpError> {
        let version = self.version(remote).await?;
        let version = version.ok_or_else(|| SftpError::NotFound(remote.to_owned()))?;
        let job = Job {
            remote: remote.as_bytes().to_vec(),
            local: local.to_owned(),
            size: version.size,
        };
        self.download_file(&job, true, progress).await?;
        Ok(version)
    }

    async fn download_file(
        &self,
        job: &Job,
        overwrite: bool,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<u64, SftpError> {
        let label = String::from_utf8_lossy(&job.remote);
        let opened = self
            .0
            .open(&job.remote, OpenFlags::READ, FileAttributes::empty())
            .await;
        let handle = opened
            .map_err(|error| SftpError::new(error, &label))?
            .handle;
        let handle: &[u8] = handle.as_ref();
        let copied = self.copy(handle, job, &label, overwrite, progress).await;
        // Isinya sudah tersimpan atau sudah gagal; kegagalan menutup tidak mengubah hasilnya.
        let _ = self.0.close(handle.to_vec()).await;
        copied
    }

    async fn copy(
        &self,
        handle: &[u8],
        job: &Job,
        label: &str,
        overwrite: bool,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<u64, SftpError> {
        let failed = |source| local_error(&job.local, source);
        let (temp, mut output) = Output::create(&job.local).await?;
        let done = self
            .read_to(handle, job.size, label, &mut output, &failed, progress)
            .await?;
        Output::finish(temp, output, &job.local, overwrite).await?;
        Ok(done)
    }

    /// Isi `remote` ke `output`, untuk salin antar-server. `size` dari isi folder; file yang sudah berubah ukurannya tetap
    /// tersalin utuh. Kegagalan menulis ke `output` menjadi `failed`.
    pub(crate) async fn read_file(
        &self,
        remote: &str,
        size: u64,
        output: &mut (dyn AsyncWrite + Send + Unpin),
        failed: &(dyn Fn(io::Error) -> SftpError + Sync),
    ) -> Result<u64, SftpError> {
        let opened = self
            .0
            .open(remote, OpenFlags::READ, FileAttributes::empty())
            .await;
        let handle = opened
            .map_err(|error| SftpError::new(error, remote))?
            .handle;
        let read = self
            .read_to(handle.as_ref(), size, remote, output, failed, &|_| {})
            .await;
        let _ = self.0.close(handle).await;
        read
    }

    async fn read_to(
        &self,
        handle: &[u8],
        size: u64,
        label: &str,
        output: &mut (dyn AsyncWrite + Send + Unpin),
        failed: &(dyn Fn(io::Error) -> SftpError + Sync),
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<u64, SftpError> {
        let mut done = 0;

        // Bagian yang ukurannya sudah diketahui dibaca dengan banyak permintaan sekaligus. Tanpa itu, kecepatannya
        // dibatasi satu potongan per perjalanan ke server.
        let chunk = u64::from(CHUNK);
        let mut chunks = stream::iter((0..size.div_ceil(chunk)).map(|index| {
            let offset = index * chunk;
            // Muat di u32 karena paling besar CHUNK.
            let length = (size - offset).min(chunk) as u32;
            async move {
                let data = self.read_chunk(handle, offset, length, label).await?;
                Ok::<_, SftpError>((data.len() < length as usize, data))
            }
        }))
        .buffered(READS_AT_ONCE);
        let mut ended = false;
        while let Some((short, data)) = chunks.try_next().await? {
            output.write_all(&data).await.map_err(failed)?;
            done += data.len() as u64;
            progress(done);
            if short {
                ended = true; // File-nya menyusut sejak ukurannya dibaca.
                break;
            }
        }
        drop(chunks);
        // File yang bertambah, misalnya log, atau yang ukurannya selalu 0 seperti di /proc.
        while !ended {
            let data = self.read_chunk(handle, done, CHUNK, label).await?;
            output.write_all(&data).await.map_err(failed)?;
            done += data.len() as u64;
            progress(done);
            ended = data.len() < CHUNK as usize;
        }
        output.flush().await.map_err(failed)?;
        Ok(done)
    }

    /// Paling banyak `length` byte pertama `remote`, misalnya untuk mengetahui teks atau bukan sebelum mengunduh.
    pub async fn peek(&self, remote: &str, length: u32) -> Result<Vec<u8>, SftpError> {
        let opened = self
            .0
            .open(remote, OpenFlags::READ, FileAttributes::empty())
            .await;
        let handle = opened
            .map_err(|error| SftpError::new(error, remote))?
            .handle;
        let read = self.read_chunk(handle.as_ref(), 0, length, remote).await;
        let _ = self.0.close(handle).await;
        read
    }

    /// Server boleh mengirim lebih sedikit dari yang diminta. Hasil yang lebih pendek dari `length` berarti akhir file.
    async fn read_chunk(
        &self,
        handle: &[u8],
        offset: u64,
        length: u32,
        label: &str,
    ) -> Result<Vec<u8>, SftpError> {
        let mut chunk = Vec::new();
        while let Some(missing) = length
            .checked_sub(chunk.len() as u32)
            .filter(|missing| *missing > 0)
        {
            let position = offset + chunk.len() as u64;
            match self.0.read(handle.to_vec(), position, missing).await {
                Ok(data) if data.data.is_empty() => break,
                Ok(data) if data.data.len() > missing as usize => {
                    return Err(SftpError::Failed(label.to_owned()));
                }
                Ok(data) if chunk.is_empty() => chunk = data.data,
                Ok(data) => chunk.extend(data.data),
                Err(ProtocolError::Status(status)) if status.status_code == StatusCode::Eof => {
                    break;
                }
                Err(error) => return Err(SftpError::new(error, label)),
            }
        }
        Ok(chunk)
    }
}

impl Fetch for Sftp {
    fn fetch(
        &self,
        job: &Job,
        overwrite: bool,
        progress: &(dyn Fn(u64) + Sync),
    ) -> impl Future<Output = Result<u64, SftpError>> + Send {
        self.download_file(job, overwrite, progress)
    }
}

/// Membuat folder, lalu menyalin file satu per satu. Kalau ada lebih dari satu, yang gagal karena dirinya sendiri dilewati.
pub(crate) async fn run_download(
    source: &impl Fetch,
    plan: Plan,
    overwrite: bool,
    progress: &(dyn Fn(u64) + Sync),
) -> Result<Summary, SftpError> {
    for directory in &plan.directories {
        tokio::fs::create_dir_all(directory)
            .await
            .map_err(|error| local_error(directory, error))?;
    }
    let only_one = plan.files.len() == 1 && plan.directories.is_empty();
    let mut summary = Summary {
        files: 0,
        bytes: 0,
        skipped: plan.skipped,
    };
    for job in &plan.files {
        let before = summary.bytes;
        let copied = source
            .fetch(job, overwrite, &|done| progress(before + done))
            .await;
        match copied {
            Ok(bytes) => {
                summary.files += 1;
                summary.bytes += bytes;
            }
            Err(error) if !only_one && error.is_about_one_entry() => {
                let path = String::from_utf8_lossy(&job.remote).into_owned();
                summary.skipped.push(path);
            }
            Err(error) => return Err(error),
        }
    }
    Ok(summary)
}

/// File lokal hasil download: ditulis ke file sementara di folder tujuan, lalu dipindah ke tempatnya.
pub(crate) struct Output;

impl Output {
    pub(crate) async fn create(
        local: &Path,
    ) -> Result<(NamedTempFile, BufWriter<File>), SftpError> {
        let failed = |source| local_error(local, source);
        let temp = create_temp(local).await.map_err(failed)?;
        let file = temp.reopen().map_err(failed)?;
        Ok((
            temp,
            BufWriter::with_capacity(WRITE_BUFFER, File::from_std(file)),
        ))
    }

    /// Tanpa `overwrite`, file yang muncul di tujuan selama download tidak ditimpa.
    pub(crate) async fn finish(
        temp: NamedTempFile,
        mut output: BufWriter<File>,
        local: &Path,
        overwrite: bool,
    ) -> Result<(), SftpError> {
        let failed = |source| local_error(local, source);
        output.flush().await.map_err(failed)?;
        drop(output);
        let target = local.to_owned();
        let saved = spawn_blocking(move || {
            if overwrite {
                temp.persist(target)
            } else {
                temp.persist_noclobber(target)
            }
            .map(drop)
            .map_err(|error| error.error)
        });
        saved
            .await
            .map_err(io::Error::from)
            .and_then(|saved| saved)
            .map_err(failed)
    }
}

pub(crate) fn local_error(path: &Path, source: io::Error) -> SftpError {
    SftpError::Local {
        path: path.to_owned(),
        source,
    }
}

/// Di folder yang sama dengan tujuannya, supaya rename-nya tidak menyalin.
async fn create_temp(target: &Path) -> io::Result<NamedTempFile> {
    let directory = target
        .parent()
        .ok_or(io::ErrorKind::InvalidInput)?
        .to_owned();
    spawn_blocking(move || {
        tempfile::Builder::new()
            .prefix(".termul-")
            .suffix(".part")
            .tempfile_in(directory)
    })
    .await?
}
