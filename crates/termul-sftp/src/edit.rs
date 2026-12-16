//! Salinan lokal sebuah file di server yang sedang diedit, dan upload perubahannya.
//!
//! Isi file server hanya diganti kalau masih sama dengan versi yang terakhir disinkronkan, atau dengan versi yang disetujui
//! user untuk ditimpa. Yang gagal terkirim tetap ada di salinan lokal.

use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

use termul_ssh::Connection;

use crate::root::Password;
use crate::{Remote, Sftp, SftpError, Version};

/// Isinya dibaca utuh ke memori, beberapa kali selama upload, jadi tetap dibatasi.
pub const MAX_SIZE: u64 = 512 * 1024 * 1024;
/// Di atas ini user ditanya dulu sebelum file dibuka atau diunggah: editor teks bisa lambat, dan setiap simpan mengunggah
/// seluruh isinya.
pub const LARGE_SIZE: u64 = 50 * 1024 * 1024;
/// Yang diperiksa untuk membedakan teks dan biner.
const SNIFFED: usize = 8 * 1024;

type Fingerprint = [u8; 32];

/// Keadaan sinkron antara salinan lokal dan server. Bisa disimpan, supaya perubahan yang belum terkirim tidak hilang kalau
/// aplikasi ditutup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Synced {
    /// Di server. `None` kalau file-nya sudah tidak ada saat user menyetujui menimpanya.
    version: Option<Version>,
    /// SHA-256 salinan lokal.
    local: Fingerprint,
    /// File di server tidak memakai CRLF, jadi CRLF dari editor Windows dikembalikan ke LF.
    lf: bool,
}

struct Prepared {
    content: Vec<u8>,
    fingerprint: Fingerprint,
    line_endings: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Uploaded {
    /// Salinan lokal sama dengan yang terakhir disinkronkan.
    Unchanged,
    Done {
        bytes: u64,
        /// CRLF dari editor diganti LF.
        line_endings: bool,
        /// Backup isi lama di server, kalau dipasang lewat sudo.
        backup: Option<String>,
    },
}

impl Synced {
    /// Mengunduh `remote` ke `local`. Hasil kedua `true` kalau isinya teks.
    pub async fn download(
        server: &Remote,
        remote: &str,
        local: &Path,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<(Self, bool), SftpError> {
        let found = server.version(remote).await?;
        if found.is_some_and(|version| version.size > MAX_SIZE) {
            return Err(SftpError::TooLargeToEdit(remote.to_owned()));
        }
        let version = server.download_to(remote, local, progress).await?;
        let content = read(local).await?;
        Ok((Self::new(Some(version), &content), is_text(&content)))
    }

    /// Salinan lokal berisi `content`, sama dengan `version` di server.
    pub fn new(version: Option<Version>, content: &[u8]) -> Self {
        Self {
            version,
            local: fingerprint(content),
            lf: has_byte_lines(content) && to_lf(content).is_none(),
        }
    }

    /// Seperti [`Synced::download`], untuk file yang tidak bisa dibaca user yang login: disalin lewat sudo.
    pub async fn download_as_root(
        sftp: &Sftp,
        connection: &Connection,
        remote: &str,
        local: &Path,
        password: Password,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<(Self, bool), SftpError> {
        let found = sftp.version(remote).await?;
        if found.is_some_and(|version| version.size > MAX_SIZE) {
            return Err(SftpError::TooLargeToEdit(remote.to_owned()));
        }
        let version = sftp
            .read_as_root(connection, remote, local, password, progress)
            .await?;
        let content = read(local).await?;
        Ok((Self::new(Some(version), &content), is_text(&content)))
    }

    /// Versi di server yang menjadi dasar salinan lokal.
    pub fn version(&self) -> Option<Version> {
        self.version
    }

    /// Salinan lokal berisi perubahan yang belum ada di server.
    pub fn is_changed(&self, content: &[u8]) -> bool {
        fingerprint(content) != self.local
    }

    /// User menyetujui menimpa versi ini, misalnya setelah [`SftpError::Changed`].
    pub fn accept(&mut self, version: Option<Version>) {
        self.version = version;
    }

    /// Mengirim isi `local` kalau berubah. Setelah gagal, keadaannya tidak berubah dan bisa dicoba lagi. `progress`
    /// menerima jumlah byte yang sudah diterima server, dari isi yang dikirim (setelah CRLF diganti LF).
    pub async fn upload(
        &mut self,
        server: &Remote,
        local: &Path,
        remote: &str,
        cancelled: &CancellationToken,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Uploaded, SftpError> {
        let Some(prepared) = self.prepare(local).await? else {
            return Ok(Uploaded::Unchanged);
        };
        let version = server
            .upload_content(
                &prepared.content,
                local,
                remote,
                self.version,
                cancelled,
                progress,
            )
            .await?;
        self.version = Some(version);
        self.local = prepared.fingerprint;
        Ok(Uploaded::Done {
            bytes: version.size,
            line_endings: prepared.line_endings,
            backup: None,
        })
    }

    /// Seperti [`Synced::upload`], tetapi lewat sudo dengan backup, hook validasi, dan rollback (lihat [`crate::root`]).
    #[expect(clippy::too_many_arguments, reason = "semua dibutuhkan script sudo")]
    pub async fn upload_as_root(
        &mut self,
        sftp: &Sftp,
        connection: &Connection,
        local: &Path,
        remote: &str,
        hook: &str,
        password: Password,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Uploaded, SftpError> {
        let Some(prepared) = self.prepare(local).await? else {
            return Ok(Uploaded::Unchanged);
        };
        let installed = sftp
            .install_as_root(
                connection,
                &prepared.content,
                remote,
                self.version,
                hook,
                password,
                progress,
            )
            .await?;
        // Tanpa versi baru, pemeriksaan konflik berikutnya dilewati script; ini hanya kalau file-nya tidak bisa di-stat.
        self.version = installed.version;
        self.local = prepared.fingerprint;
        Ok(Uploaded::Done {
            bytes: prepared.content.len() as u64,
            line_endings: prepared.line_endings,
            backup: Some(installed.backup),
        })
    }

    /// Ukuran yang akan dikirim untuk `content`: tanpa CR dari CRLF kalau file di server memakai LF. Untuk progres.
    pub fn upload_size(&self, content: &[u8]) -> u64 {
        let crlf = if self.lf && has_byte_lines(content) {
            content.windows(2).filter(|pair| pair == b"\r\n").count()
        } else {
            0
        };
        (content.len() - crlf) as u64
    }

    /// Isi yang akan dikirim, atau `None` kalau tidak berubah sejak sinkron terakhir.
    async fn prepare(&self, local: &Path) -> Result<Option<Prepared>, SftpError> {
        let content = read(local).await?;
        let fingerprint = fingerprint(&content);
        if fingerprint == self.local {
            return Ok(None);
        }
        let converted = (self.lf && has_byte_lines(&content))
            .then(|| to_lf(&content))
            .flatten();
        Ok(Some(Prepared {
            line_endings: converted.is_some(),
            content: converted.unwrap_or(content),
            fingerprint,
        }))
    }
}

/// File yang sedang ditulis editor bisa terkunci sebentar; pemanggil mencobanya lagi.
pub async fn read(path: &Path) -> Result<Vec<u8>, SftpError> {
    let failed = |source| SftpError::LocalRead {
        path: path.to_owned(),
        source,
    };
    let size = tokio::fs::metadata(path).await.map_err(failed)?.len();
    if size > MAX_SIZE {
        return Err(SftpError::TooLargeToEdit(path.display().to_string()));
    }
    tokio::fs::read(path).await.map_err(failed)
}

fn fingerprint(content: &[u8]) -> Fingerprint {
    Sha256::digest(content).into()
}

/// Byte yang diperiksa dari awal file untuk [`is_text_start`].
pub const TEXT_SNIFF: u32 = SNIFFED as u32;

/// Awal sebuah file, sepanjang [`TEXT_SNIFF`], adalah teks.
pub fn is_text_start(start: &[u8]) -> bool {
    is_text(start)
}

/// Awal file lokal ini teks. File yang tidak bisa dibaca dianggap bukan teks.
pub fn looks_like_text(path: &Path) -> bool {
    use std::io::Read;
    let mut start = Vec::with_capacity(SNIFFED);
    let read = std::fs::File::open(path)
        .and_then(|file| file.take(SNIFFED as u64).read_to_end(&mut start));
    read.is_ok() && is_text(&start)
}

/// Seperti `git`: file teks tidak memuat byte nol, kecuali UTF-16 yang ditandai BOM.
fn is_text(content: &[u8]) -> bool {
    let start = &content[..content.len().min(SNIFFED)];
    is_utf16(start) || !start.contains(&0)
}

fn is_utf16(content: &[u8]) -> bool {
    content.starts_with(b"\xff\xfe") || content.starts_with(b"\xfe\xff")
}

/// Teks yang akhir barisnya byte CR dan LF. Di UTF-16, dua byte itu bisa menjadi satu huruf.
fn has_byte_lines(content: &[u8]) -> bool {
    is_text(content) && !is_utf16(content)
}

/// `None` kalau tidak ada CRLF. CR yang berdiri sendiri dibiarkan.
fn to_lf(content: &[u8]) -> Option<Vec<u8>> {
    let mut converted = Vec::with_capacity(content.len());
    for (index, byte) in content.iter().enumerate() {
        if *byte != b'\r' || content.get(index + 1) != Some(&b'\n') {
            converted.push(*byte);
        }
    }
    (converted.len() != content.len()).then_some(converted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ukuran_upload_tanpa_cr_dari_crlf_kalau_server_memakai_lf() {
        let lf = Synced::new(None, b"a\nb\n");
        assert_eq!(lf.upload_size(b"a\r\nb\r\nc\rd"), 7);
        assert_eq!(lf.upload_size(&to_lf(b"a\r\nb\r\nc\rd").unwrap()), 7);
        let crlf = Synced::new(None, b"a\r\nb\r\n");
        assert_eq!(crlf.upload_size(b"a\r\nb\r\n"), 6);
    }

    #[test]
    fn crlf_menjadi_lf_tanpa_mengubah_yang_lain() {
        assert_eq!(to_lf(b"a\r\nb\n").as_deref(), Some(&b"a\nb\n"[..]));
        assert_eq!(to_lf(b"a\r\r\nb\r").as_deref(), Some(&b"a\r\nb\r"[..]));
        assert_eq!(to_lf(b"a\rb\n"), None);
        assert_eq!(to_lf(b""), None);
    }

    #[test]
    fn file_lokal_teks_atau_biner() {
        let dir = tempfile::tempdir().unwrap();
        let (text, jar) = (dir.path().join("a.sh"), dir.path().join("a.jar"));
        std::fs::write(
            &text,
            "echo halo
",
        )
        .unwrap();
        std::fs::write(&jar, b"PK    ").unwrap();
        assert!(looks_like_text(&text));
        assert!(!looks_like_text(&jar) && !looks_like_text(&dir.path().join("hilang")));
    }

    #[test]
    fn teks_dan_biner_dibedakan() {
        assert!(is_text(b"") && is_text("é\n".as_bytes()) && is_text(b"\xff\xfea\0"));
        assert!(!is_text(b"\x7fELF\x02\x01\0"));
        assert!(has_byte_lines(b"a\r\n") && !has_byte_lines(b"\xff\xfe\r\n"));
    }
}
