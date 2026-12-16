//! Operasi file remote lewat SFTP. Stream-nya dari `termul-ssh`; crate ini tidak tahu cara menyambung.
//!
//! Nama, ukuran, dan isi folder datang dari server, jadi tidak dipercaya: jumlahnya dibatasi, dan nama file diperiksa
//! sebelum dipakai di disk lokal.

mod copy;
mod download;
pub mod edit;
pub mod ftp;
mod manage;
pub mod paths;
pub mod root;
mod upload;

pub use copy::{CopyPlan, copy_problem};
pub use download::Plan;
pub use upload::{Protected, UploadPlan};

use std::io;
use std::path::PathBuf;

use futures_util::{StreamExt, stream};
use russh_sftp::client::error::Error as ProtocolError;
use russh_sftp::client::{Config, RawSftpSession};
use russh_sftp::extensions::POSIX_RENAME;
use russh_sftp::protocol::{File, FileAttributes, StatusCode};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncWrite};

/// Permintaan baca yang dikirim sekaligus bisa menunggu giliran di jaringan lambat, jadi lebih lama dari bawaannya.
const REQUEST_TIMEOUT_SECS: u64 = 60;
/// Isi satu folder yang dibaca.
const MAX_ENTRIES: usize = 50_000;
/// Ukuran potongan yang pasti didukung semua server.
const CHUNK: u32 = 32 * 1024;
/// Batas seluruh folder yang diunduh atau diunggah.
const MAX_ITEMS: usize = 200_000;
const MAX_DEPTH: usize = 64;
/// Symlink yang diperiksa tujuannya per folder, dan yang diperiksa sekaligus.
const MAX_LINKS: usize = 1000;
const LINKS_AT_ONCE: usize = 64;

/// Pesannya untuk user, dan tidak pernah memuat teks dari server selain path.
#[derive(Debug, thiserror::Error)]
pub enum SftpError {
    #[error("Tidak ditemukan: {0}")]
    NotFound(String),
    #[error("Tidak punya izin untuk {0}")]
    Denied(String),
    #[error("Server gagal memproses {0}")]
    Failed(String),
    #[error("Server tidak merespons")]
    TimedOut,
    #[error("Koneksi SFTP terputus")]
    Closed,
    #[error("Isi folder terlalu banyak atau terlalu dalam: {0}")]
    TooLarge(String),
    #[error("Terlalu besar untuk diedit (paling besar 512 MB). Pakai Unduh dan Unggah: {0}")]
    TooLargeToEdit(String),
    #[error("Nama {0} tidak bisa dipakai di komputer ini")]
    LocalName(String),
    #[error("Gagal menulis {}: {source}", path.display())]
    Local { path: PathBuf, source: io::Error },
    #[error("Gagal membaca {}: {source}", path.display())]
    LocalRead { path: PathBuf, source: io::Error },
    #[error("Nama {0} tidak bisa dipakai di server")]
    RemoteName(String),
    #[error("Sudah ada di server: {0}")]
    Exists(String),
    /// Isi yang akan ditimpa bukan lagi yang dilihat user.
    #[error("Sudah berubah di server: {0}")]
    Changed(String),
    #[error("Bukan file biasa: {0}")]
    NotAFile(String),
    /// Menimpa berarti mengganti file-nya, dan file baru selalu milik user yang login.
    #[error("{0} tidak ditimpa, karena pemilik atau grupnya akan berubah")]
    OwnerWouldChange(String),
    /// Hanya di server tanpa rename yang menimpa, kalau dua rename berturut-turut gagal.
    #[error("Gagal mengganti {path}. Isi lamanya ada di {aside}")]
    LeftAside { path: String, aside: String },
    #[error("Dibatalkan")]
    Cancelled,
    #[error("{0} tidak disalin: sumber dan tujuannya file yang sama")]
    SameLocation(String),
    #[error("{0} tidak disalin: folder tidak bisa disalin ke dalam dirinya sendiri")]
    IntoItself(String),
    /// Folder data aplikasi atau `~/.ssh` di PC.
    #[error("Dilindungi TermUL, jadi tidak dipakai: {0}")]
    Protected(String),
    /// Server meminta password sudo, dan belum ada yang diberikan.
    #[error("sudo meminta password")]
    SudoPasswordNeeded,
    #[error("{}", if *stored { "Password sudo di vault ditolak server. Perbarui password sudo di profil host" } else { "Password sudo salah" })]
    SudoWrongPassword { stored: bool },
    #[error("User ini tidak punya hak sudo untuk {0}")]
    SudoDenied(String),
    /// Pesannya dari server.
    #[error("Gagal memasang dengan sudo: {0}")]
    Sudo(String),
    /// Hook validasi menolak isi baru. Pesannya output hook dari server.
    #[error("{}", validation(path, hook, output, *rolled_back))]
    Validation {
        path: String,
        hook: String,
        output: String,
        rolled_back: bool,
    },
}

fn validation(path: &str, hook: &str, output: &str, rolled_back: bool) -> String {
    let result = if rolled_back {
        "Isi lamanya sudah dikembalikan"
    } else {
        "Isi lamanya GAGAL dikembalikan; periksa file ini dan backup-nya di /var/backups/termul"
    };
    format!("Validasi `{hook}` menolak {path}. {result}. {output}")
}

impl SftpError {
    fn new(error: ProtocolError, path: &str) -> Self {
        match error {
            ProtocolError::Status(status) => match status.status_code {
                StatusCode::NoSuchFile => Self::NotFound(path.to_owned()),
                StatusCode::PermissionDenied => Self::Denied(path.to_owned()),
                StatusCode::NoConnection | StatusCode::ConnectionLost => Self::Closed,
                _ => Self::Failed(path.to_owned()),
            },
            ProtocolError::Timeout => Self::TimedOut,
            ProtocolError::Limited(_) => Self::Failed(path.to_owned()),
            _ => Self::Closed,
        }
    }

    /// Hanya menyangkut satu file atau folder, jadi yang lain masih bisa dilanjutkan.
    fn is_about_one_entry(&self) -> bool {
        matches!(
            self,
            Self::NotFound(_)
                | Self::Denied(_)
                | Self::Failed(_)
                | Self::LocalName(_)
                | Self::LocalRead { .. }
                | Self::RemoteName(_)
                | Self::Exists(_)
                | Self::Changed(_)
                | Self::NotAFile(_)
                | Self::OwnerWouldChange(_)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Directory,
    /// Device, socket, atau symlink yang tujuannya tidak ada.
    Other,
}

impl Kind {
    fn of(attributes: &FileAttributes) -> Self {
        if attributes.is_dir() {
            Self::Directory
        } else if attributes.is_regular() {
            Self::File
        } else {
            Self::Other
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Byte yang bukan UTF-8 diganti, jadi nama seperti itu hanya bisa ditampilkan.
    pub name: String,
    /// Untuk symlink, jenis dan ukuran tujuannya.
    pub kind: Kind,
    pub link: bool,
    pub size: u64,
    /// Detik sejak 1970.
    pub modified: Option<u32>,
    /// Bit izin saja, misalnya `0o644`.
    pub mode: Option<u32>,
    pub owner: String,
    pub group: String,
}

impl Entry {
    fn new(file: &File) -> Self {
        let attributes = &file.attrs;
        let (owner, group) = owner_and_group(&file.longname).unwrap_or_else(|| {
            let id = |id: Option<u32>| id.map(|id| id.to_string()).unwrap_or_default();
            (id(attributes.uid), id(attributes.gid))
        });
        Self {
            name: file.filename.to_string_lossy().into_owned(),
            kind: Kind::of(attributes),
            link: attributes.is_symlink(),
            size: attributes.len(),
            modified: attributes.mtime,
            mode: attributes.permissions.map(|mode| mode & 0o7777),
            owner,
            group,
        }
    }
}

/// SFTP versi 3 hanya mengirim nama pemilik di baris berformat `ls -l`.
fn owner_and_group(long_name: &str) -> Option<(String, String)> {
    let mut parts = long_name.split_whitespace();
    let (mode, links) = (parts.next()?, parts.next()?);
    let (owner, group, _size) = (parts.next()?, parts.next()?, parts.next()?);
    let is_listing = mode.len() >= 10 && links.bytes().all(|byte| byte.is_ascii_digit());
    is_listing.then(|| (owner.to_owned(), group.to_owned()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// Folder ini berisi lebih banyak dari yang dibaca.
    pub truncated: bool,
}

/// Untuk mengetahui apakah sebuah file di server sudah berubah. Waktunya hanya teliti sampai detik, jadi perubahan dalam
/// detik yang sama dengan ukuran yang sama tidak terlihat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub size: u64,
    pub modified: Option<u32>,
}

impl Version {
    fn of(attributes: &FileAttributes) -> Self {
        Self {
            size: attributes.len(),
            modified: attributes.mtime,
        }
    }
}

/// Hasil download atau upload.
#[derive(Debug, PartialEq, Eq)]
pub struct Summary {
    pub files: usize,
    pub bytes: u64,
    /// Path yang tidak ikut. Untuk upload yang ditolak server, pesannya.
    pub skipped: Vec<String>,
}

/// Satu channel SFTP. Men-drop nilai ini menutup channel-nya.
pub struct Sftp(RawSftpSession, Extensions);

struct Extensions {
    /// Rename yang menimpa tujuannya secara atomic.
    posix_rename: bool,
}

impl Sftp {
    pub async fn open(
        stream: impl AsyncRead + AsyncWrite + Unpin + Send + 'static,
    ) -> Result<Self, SftpError> {
        let config = Config {
            request_timeout_secs: REQUEST_TIMEOUT_SECS,
            ..Config::default()
        };
        let session = RawSftpSession::new_with_config(stream, config);
        let version = session
            .init()
            .await
            .map_err(|error| SftpError::new(error, "SFTP"))?;
        let extensions = Extensions {
            posix_rename: version.extensions.contains_key(POSIX_RENAME),
        };
        Ok(Self(session, extensions))
    }

    /// Path absolut tanpa `..` dan symlink. Path relatif dihitung dari folder home, jadi `.` adalah folder home.
    pub async fn canonicalize(&self, path: &str) -> Result<String, SftpError> {
        let failed = |error| SftpError::new(error, path);
        let name = self.0.realpath(path).await.map_err(failed)?;
        let file = name.files.into_iter().next();
        file.map(|file| file.filename.to_string_lossy().into_owned())
            .ok_or_else(|| SftpError::Failed(path.to_owned()))
    }

    /// `None` kalau tidak ada. Symlink diikuti.
    pub async fn version(&self, path: &str) -> Result<Option<Version>, SftpError> {
        match self.0.stat(path).await {
            Ok(found) if found.attrs.is_regular() => Ok(Some(Version::of(&found.attrs))),
            Ok(_) => Err(SftpError::NotAFile(path.to_owned())),
            Err(error) => match SftpError::new(error, path) {
                SftpError::NotFound(_) => Ok(None),
                error => Err(error),
            },
        }
    }

    /// Isi folder tanpa `.` dan `..`, sesuai urutan server.
    pub async fn list(&self, directory: &str) -> Result<Listing, SftpError> {
        let (files, truncated) = self.read_directory(directory).await?;
        let mut entries: Vec<_> = files.iter().map(Entry::new).collect();
        let links: Vec<_> = (0..entries.len())
            .filter(|index| entries[*index].link)
            .take(MAX_LINKS)
            .collect();
        let targets: Vec<_> = stream::iter(links)
            .map(|index| {
                let path = paths::join(directory, &files[index].filename);
                async move { (index, self.0.stat(path).await) }
            })
            .buffer_unordered(LINKS_AT_ONCE)
            .collect()
            .await;
        for (index, target) in targets {
            if let Ok(target) = target {
                entries[index].kind = Kind::of(&target.attrs);
                entries[index].size = target.attrs.len();
            }
        }
        Ok(Listing { entries, truncated })
    }

    async fn read_directory(
        &self,
        directory: impl AsRef<[u8]>,
    ) -> Result<(Vec<File>, bool), SftpError> {
        let label = String::from_utf8_lossy(directory.as_ref()).into_owned();
        let failed = |error| SftpError::new(error, &label);
        let handle = self.0.opendir(&directory).await.map_err(failed)?.handle;
        let mut files = Vec::new();
        let result = loop {
            if files.len() >= MAX_ENTRIES {
                files.truncate(MAX_ENTRIES);
                break Ok(true);
            }
            match self.0.readdir(handle.clone()).await {
                // Server yang benar mengirim status selesai, bukan daftar kosong.
                Ok(batch) if batch.files.is_empty() => break Ok(false),
                Ok(batch) => files.extend(
                    batch
                        .files
                        .into_iter()
                        .filter(|file| file.filename != "." && file.filename != ".."),
                ),
                Err(ProtocolError::Status(status)) if status.status_code == StatusCode::Eof => {
                    break Ok(false);
                }
                Err(error) => break Err(failed(error)),
            }
        };
        // Hasilnya sudah di tangan; kegagalan menutup tidak mengubah apa pun.
        let _ = self.0.close(handle).await;
        result.map(|truncated| (files, truncated))
    }
}

/// Sumber file panel: SFTP lewat koneksi SSH, atau FTP. Operasinya sama, kecuali yang hanya ada di SFTP (edit sebagai
/// root, membaca awal file, dan pemeriksaan pemilik file).
pub enum Remote {
    Sftp(std::sync::Arc<Sftp>),
    Ftp(Box<ftp::Ftp>),
}

impl Remote {
    /// `None` untuk FTP.
    pub fn sftp(&self) -> Option<std::sync::Arc<Sftp>> {
        match self {
            Self::Sftp(sftp) => Some(std::sync::Arc::clone(sftp)),
            Self::Ftp(_) => None,
        }
    }

    pub async fn canonicalize(&self, path: &str) -> Result<String, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.canonicalize(path).await,
            Self::Ftp(ftp) => ftp.canonicalize(path).await,
        }
    }

    /// Path absolut sebuah file untuk diedit. Lewat SFTP symlink diikuti, jadi satu file tidak diedit lewat dua path;
    /// lewat FTP path-nya hanya dirapikan.
    pub async fn file_path(&self, path: &str) -> Result<String, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.canonicalize(path).await,
            Self::Ftp(ftp) => Ok(ftp.file_path(path)),
        }
    }

    /// Lihat [`Sftp::download_to`].
    pub async fn download_to(
        &self,
        remote: &str,
        local: &std::path::Path,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Version, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.download_to(remote, local, progress).await,
            Self::Ftp(ftp) => ftp.download_to(remote, local, progress).await,
        }
    }

    /// Lihat [`Sftp::require_replaceable`]. Lewat FTP pemilik file tidak diperiksa.
    pub async fn require_replaceable(&self, path: &str) -> Result<(), SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.require_replaceable(path).await,
            Self::Ftp(ftp) => ftp.require_replaceable(path).await,
        }
    }

    pub(crate) async fn upload_content(
        &self,
        content: &[u8],
        local: &std::path::Path,
        remote: &str,
        expected: Option<Version>,
        cancelled: &tokio_util::sync::CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Version, SftpError> {
        match self {
            Self::Sftp(sftp) => {
                sftp.upload_content(content, local, remote, expected, cancelled, progress)
                    .await
            }
            Self::Ftp(ftp) => {
                ftp.upload_content(content, local, remote, expected, cancelled, progress)
                    .await
            }
        }
    }

    pub async fn list(&self, directory: &str) -> Result<Listing, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.list(directory).await,
            Self::Ftp(ftp) => ftp.list(directory).await,
        }
    }

    pub async fn version(&self, path: &str) -> Result<Option<Version>, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.version(path).await,
            Self::Ftp(ftp) => ftp.version(path).await,
        }
    }

    pub async fn plan_download(
        &self,
        sources: &[String],
        target: &std::path::Path,
    ) -> Result<Plan, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.plan_download(sources, target).await,
            Self::Ftp(ftp) => ftp.plan_download(sources, target).await,
        }
    }

    pub async fn download(
        &self,
        plan: Plan,
        overwrite: bool,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Summary, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.download(plan, overwrite, progress).await,
            Self::Ftp(ftp) => ftp.download(plan, overwrite, progress).await,
        }
    }

    pub async fn existing(&self, plan: &UploadPlan) -> Result<Vec<String>, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.existing(plan).await,
            Self::Ftp(ftp) => ftp.existing(plan).await,
        }
    }

    pub async fn upload(
        &self,
        plan: UploadPlan,
        overwrite: bool,
        cancelled: &tokio_util::sync::CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Summary, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.upload(plan, overwrite, cancelled, progress).await,
            Self::Ftp(ftp) => ftp.upload(plan, overwrite, cancelled, progress).await,
        }
    }

    pub async fn make_directory(&self, directory: &str, name: &str) -> Result<(), SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.make_directory(directory, name).await,
            Self::Ftp(ftp) => ftp.make_directory(directory, name).await,
        }
    }

    pub async fn rename(&self, path: &str, name: &str) -> Result<(), SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.rename(path, name).await,
            Self::Ftp(ftp) => ftp.rename(path, name).await,
        }
    }

    pub async fn set_mode(&self, path: &str, mode: u32) -> Result<(), SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.set_mode(path, mode).await,
            Self::Ftp(ftp) => ftp.set_mode(path, mode).await,
        }
    }

    pub async fn delete(
        &self,
        sources: &[String],
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<u64, SftpError> {
        match self {
            Self::Sftp(sftp) => sftp.delete(sources, progress).await,
            Self::Ftp(ftp) => ftp.delete(sources, progress).await,
        }
    }

    pub async fn close(&self) {
        if let Self::Ftp(ftp) = self {
            ftp.close().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pemilik_dibaca_dari_baris_ls() {
        let line = "-rw-r-----    1 root     adm          1234 Dec  8 10:00 syslog";
        assert_eq!(
            owner_and_group(line),
            Some(("root".to_owned(), "adm".to_owned()))
        );
        for other in ["", "syslog", "-rw-r----- x root adm 1 Dec", "total 1 2 3 4"] {
            assert_eq!(owner_and_group(other), None, "{other}");
        }
    }

    #[test]
    fn jenis_file_dari_mode() {
        let kind = |permissions| {
            Kind::of(&FileAttributes {
                permissions: Some(permissions),
                ..FileAttributes::empty()
            })
        };
        assert_eq!(kind(0o100_644), Kind::File);
        assert_eq!(kind(0o040_755), Kind::Directory);
        assert_eq!(kind(0o140_755), Kind::Other); // socket
        assert_eq!(kind(0o060_660), Kind::Other); // block device
    }
}
