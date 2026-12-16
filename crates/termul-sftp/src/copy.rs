//! Salin antar-server: file dan folder dari satu server ke folder di server lain (atau server yang sama lewat tab lain),
//! seperti "Upload ke" di versi Java. Isinya mengalir langsung dari server sumber ke server tujuan lewat pipa di memori
//! yang dibatasi, tanpa salinan di disk lokal.
//!
//! Penulisan di tujuan sama dengan upload: file sementara lalu rename, tidak menimpa tanpa persetujuan, dan mode file lama
//! dipertahankan. File baru memakai mode file sumber.

use std::collections::HashSet;
use std::io;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, AsyncWrite, DuplexStream, ReadBuf};
use tokio_util::sync::CancellationToken;

use crate::upload::{Deliver, Expected, Job as UploadJob, Put, run_jobs};
use crate::{Kind, MAX_DEPTH, MAX_ITEMS, Remote, Sftp, SftpError, Summary, Version, paths};

/// Isi yang boleh tertahan di antara server sumber dan tujuan.
const PIPE: usize = 256 * 1024;

/// Jenis, ukuran, dan mode sebuah path di server sumber.
pub(crate) struct Found {
    pub(crate) kind: Kind,
    pub(crate) size: u64,
    pub(crate) mode: Option<u32>,
}

struct Job {
    source: String,
    size: u64,
    upload: UploadJob,
}

/// Yang akan disalin. Isi folder di server sumber dibaca dulu, supaya jumlah byte-nya diketahui sejak awal.
#[derive(Default)]
pub struct CopyPlan {
    /// File atau folder di tingkat teratas, di server tujuan.
    roots: Vec<String>,
    /// Di server tujuan. Induk selalu sebelum isinya.
    directories: Vec<String>,
    files: Vec<Job>,
    skipped: Vec<String>,
    bytes: u64,
}

impl CopyPlan {
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// File atau folder yang akan dibuat di tingkat teratas, untuk memeriksa apa yang sudah ada di tujuan.
    pub fn roots(&self) -> &[String] {
        &self.roots
    }

    fn add(&mut self, source: String, target: String, found: &Found) {
        self.bytes = self.bytes.saturating_add(found.size);
        self.files.push(Job {
            upload: UploadJob {
                local: PathBuf::from(&source),
                remote: target,
                mode: found.mode,
            },
            source,
            size: found.size,
        });
    }

    fn len(&self) -> usize {
        self.files.len() + self.directories.len() + self.skipped.len()
    }
}

/// Salinan yang tidak masuk akal di server yang sama: ke tempatnya sendiri, atau folder ke dalam dirinya sendiri.
pub fn copy_problem(source: &str, directory: bool, target: &str) -> Option<SftpError> {
    if paths::join_text(target, paths::name(source)) == source {
        return Some(SftpError::SameLocation(source.to_owned()));
    }
    let inside = target == source || target.starts_with(&format!("{source}/"));
    (directory && inside).then(|| SftpError::IntoItself(source.to_owned()))
}

impl Remote {
    /// Menyiapkan salinan `sources` (path absolut di server ini) ke folder `directory` di server lain. `same_server`
    /// kalau tujuannya server ini juga, supaya salinan ke tempatnya sendiri ditolak. Symlink yang dipilih langsung diikuti.
    /// Di dalam folder, symlink ke folder dilewati karena bisa berputar, dan lewat FTP semua symlink dilewati karena
    /// tujuannya tidak terlihat.
    pub async fn plan_copy(
        &self,
        sources: &[String],
        directory: &str,
        same_server: bool,
    ) -> Result<CopyPlan, SftpError> {
        let mut plan = CopyPlan::default();
        let mut names = HashSet::new();
        for source in sources {
            let name = paths::name(source);
            if !paths::is_new_name(name) || !names.insert(name) {
                return Err(SftpError::RemoteName(source.clone()));
            }
            let target = paths::join_text(directory, name);
            let found = self.stat_followed(source).await?;
            if same_server
                && let Some(problem) =
                    copy_problem(source, found.kind == Kind::Directory, directory)
            {
                return Err(problem);
            }
            match found.kind {
                Kind::File => plan.add(source.clone(), target.clone(), &found),
                Kind::Directory => self.plan_tree(&mut plan, source, &target).await?,
                Kind::Other => return Err(SftpError::NotAFile(source.clone())),
            }
            plan.roots.push(target);
        }
        Ok(plan)
    }

    async fn plan_tree(
        &self,
        plan: &mut CopyPlan,
        source: &str,
        target: &str,
    ) -> Result<(), SftpError> {
        let follows_links = matches!(self, Self::Sftp(_));
        let mut pending = vec![(source.to_owned(), target.to_owned(), 0)];
        while let Some((source, target, depth)) = pending.pop() {
            let entries = match self.list(&source).await {
                Ok(listing) if !listing.truncated && depth <= MAX_DEPTH => listing.entries,
                Ok(_) => return Err(SftpError::TooLarge(source)),
                Err(error) if depth > 0 && error.is_about_one_entry() => {
                    plan.skipped.push(source);
                    continue;
                }
                Err(error) => return Err(error),
            };
            plan.directories.push(target.clone());
            for entry in entries {
                let from = paths::join_text(&source, &entry.name);
                let to =
                    paths::is_new_name(&entry.name).then(|| paths::join_text(&target, &entry.name));
                match (to, entry.kind, entry.link) {
                    // Lewat SFTP, symlink ke file sudah membawa jenis dan ukuran tujuannya. Lewat FTP, yang terlihat
                    // hanya link-nya.
                    (Some(to), Kind::File, link) if !link || follows_links => plan.add(
                        from,
                        to,
                        &Found {
                            kind: Kind::File,
                            size: entry.size,
                            mode: entry.mode,
                        },
                    ),
                    (Some(to), Kind::Directory, false) => pending.push((from, to, depth + 1)),
                    _ => plan.skipped.push(from),
                }
                if plan.len() + pending.len() > MAX_ITEMS {
                    return Err(SftpError::TooLarge(source));
                }
            }
        }
        Ok(())
    }

    /// Menyalin `plan` dari `source` ke server ini. `overwrite` hanya boleh `true` setelah user menyetujui yang sudah ada
    /// di tujuan. `progress` menerima jumlah byte yang sudah diterima server ini. Kalau `cancelled`, hasilnya
    /// [`SftpError::Cancelled`] dan file sementaranya terhapus.
    pub async fn copy_from(
        &self,
        source: &Remote,
        plan: CopyPlan,
        overwrite: bool,
        cancelled: &CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Summary, SftpError> {
        let send = FromServer {
            source,
            target: self,
            cancelled,
        };
        let CopyPlan {
            directories,
            files,
            skipped,
            ..
        } = plan;
        run_jobs(
            self,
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

    /// File atau folder di antara `paths` yang sudah ada di server ini.
    pub async fn existing_paths(&self, paths: &[String]) -> Result<Vec<String>, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.existing_paths(paths).await,
            Self::Ftp(ftp) => ftp.existing_paths(paths).await,
        }
    }

    async fn stat_followed(&self, path: &str) -> Result<Found, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.stat_followed(path).await,
            Self::Ftp(ftp) => ftp.stat_followed(path).await,
        }
    }

    async fn read_file(
        &self,
        path: &str,
        size: u64,
        output: &mut (dyn AsyncWrite + Send + Unpin),
        failed: &(dyn Fn(io::Error) -> SftpError + Sync),
    ) -> Result<u64, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.read_file(path, size, output, failed).await,
            Self::Ftp(ftp) => ftp.read_file(path, output, failed, &|_| {}).await,
        }
    }
}

impl Sftp {
    async fn stat_followed(&self, path: &str) -> Result<Found, SftpError> {
        let found = self.0.stat(path).await;
        let attributes = found.map_err(|error| SftpError::new(error, path))?.attrs;
        Ok(Found {
            kind: Kind::of(&attributes),
            size: attributes.len(),
            mode: attributes.permissions.map(|mode| mode & 0o7777),
        })
    }
}

struct FromServer<'a> {
    source: &'a Remote,
    target: &'a Remote,
    cancelled: &'a CancellationToken,
}

impl Deliver<Job> for FromServer<'_> {
    async fn deliver(
        &self,
        job: &Job,
        expected: Expected,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Version, SftpError> {
        copy_file(
            self.source,
            self.target,
            job,
            expected,
            self.cancelled,
            progress,
        )
        .await
    }
}

/// Satu file: dibaca dari `source` ke pipa, sementara `target` mengunggah dari ujung lainnya.
async fn copy_file(
    source: &Remote,
    target: &Remote,
    job: &Job,
    expected: Expected,
    cancelled: &CancellationToken,
    progress: &(dyn Fn(u64) + Sync),
) -> Result<Version, SftpError> {
    let (writer, reader) = tokio::io::duplex(PIPE);
    let finished = AtomicBool::new(false);
    let read = async {
        let mut writer = writer;
        // Tujuan berhenti lebih dulu, misalnya ditolak atau dibatalkan. Kesalahan yang dilaporkan adalah milik tujuan.
        let failed = |_| SftpError::Cancelled;
        let read = source
            .read_file(&job.source, job.size, &mut writer, &failed)
            .await;
        if read.is_ok() {
            finished.store(true, Ordering::Release);
        }
        // Akhir pipa. Tanpa `finished`, tujuan menganggapnya gagal dan tidak me-rename file sementaranya.
        drop(writer);
        read
    };
    let write = async {
        let mut reader = Checked {
            inner: reader,
            finished: &finished,
        };
        let written = target
            .put(&mut reader, &job.upload, expected, cancelled, progress)
            .await;
        // Pembaca yang masih menunggu tempat di pipa langsung berhenti.
        drop(reader);
        written
    };
    match tokio::join!(read, write) {
        (_, Ok(version)) => Ok(version),
        (Ok(_) | Err(SftpError::Cancelled), Err(error)) => Err(error),
        (Err(error), Err(_)) => Err(error),
    }
}

/// Ujung baca pipa. Akhir pipa sebelum sumbernya selesai dibaca berarti sumbernya gagal, jadi menjadi kesalahan, bukan
/// akhir file: file yang terpotong tidak boleh menggantikan file di tujuan.
struct Checked<'a> {
    inner: DuplexStream,
    finished: &'a AtomicBool,
}

impl AsyncRead for Checked<'_> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buffer.filled().len();
        let this = &mut *self;
        match Pin::new(&mut this.inner).poll_read(context, buffer) {
            Poll::Ready(Ok(()))
                if buffer.filled().len() == before
                    && buffer.remaining() > 0
                    && !this.finished.load(Ordering::Acquire) =>
            {
                Poll::Ready(Err(io::Error::other(
                    "server sumber berhenti di tengah jalan",
                )))
            }
            polled => polled,
        }
    }
}

impl Put for Remote {
    async fn ensure_directory(&self, path: &str) -> Result<(), SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.ensure_directory(path).await,
            Self::Ftp(ftp) => ftp.ensure_directory(path).await,
        }
    }

    async fn put(
        &self,
        source: crate::upload::Source<'_>,
        job: &UploadJob,
        expected: Expected,
        cancelled: &CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Version, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.put(source, job, expected, cancelled, progress).await,
            Self::Ftp(ftp) => ftp.put(source, job, expected, cancelled, progress).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn di_server_yang_sama_tolak_tempatnya_sendiri_dan_folder_ke_dalam_dirinya() {
        let problem = |source, directory, target| copy_problem(source, directory, target);
        assert!(matches!(
            problem("/home/a/x.txt", false, "/home/a"),
            Some(SftpError::SameLocation(_))
        ));
        assert!(matches!(
            problem("/home/a/app", true, "/home/a"),
            Some(SftpError::SameLocation(_))
        ));
        assert!(matches!(
            problem("/home/a/app", true, "/home/a/app"),
            Some(SftpError::IntoItself(_))
        ));
        assert!(matches!(
            problem("/home/a/app", true, "/home/a/app/sub/dalam"),
            Some(SftpError::IntoItself(_))
        ));
        // Nama yang mirip bukan berarti di dalamnya.
        assert!(problem("/home/a/app", true, "/home/a/app2").is_none());
        assert!(problem("/home/a/x.txt", false, "/tmp").is_none());
        // File boleh disalin ke folder lain yang namanya sama dengan file itu.
        assert!(problem("/home/a/x", false, "/home/a/x/y").is_none());
    }

    #[tokio::test]
    async fn pipa_yang_berakhir_sebelum_sumber_selesai_menjadi_kesalahan() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        for finished in [true, false] {
            let (mut writer, reader) = tokio::io::duplex(16);
            let flag = AtomicBool::new(finished);
            let mut reader = Checked {
                inner: reader,
                finished: &flag,
            };
            writer.write_all(b"isi").await.unwrap();
            drop(writer);
            let mut content = Vec::new();
            let read = reader.read_to_end(&mut content).await;
            assert_eq!(content, b"isi");
            assert_eq!(read.is_ok(), finished);
        }
    }
}
