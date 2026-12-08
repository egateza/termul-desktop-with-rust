//! Salinan lokal sebuah file di server yang sedang diedit, dan upload perubahannya.
//!
//! Isi file server hanya diganti kalau masih sama dengan versi yang terakhir disinkronkan, atau dengan versi yang disetujui
//! user untuk ditimpa. Yang gagal terkirim tetap ada di salinan lokal.

use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

use crate::{Sftp, SftpError, Version};

/// Isinya dibaca utuh ke memori, dan editor teks tidak berguna untuk file yang jauh lebih besar.
pub const MAX_SIZE: u64 = 50 * 1024 * 1024;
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

#[derive(Debug, PartialEq, Eq)]
pub enum Uploaded {
    /// Salinan lokal sama dengan yang terakhir disinkronkan.
    Unchanged,
    Done {
        bytes: u64,
        /// CRLF dari editor diganti LF.
        line_endings: bool,
    },
}

impl Synced {
    /// Mengunduh `remote` ke `local`. Hasil kedua `true` kalau isinya teks.
    pub async fn download(
        sftp: &Sftp,
        remote: &str,
        local: &Path,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<(Self, bool), SftpError> {
        let found = sftp.version(remote).await?;
        if found.is_some_and(|version| version.size > MAX_SIZE) {
            return Err(SftpError::TooLargeToEdit(remote.to_owned()));
        }
        let version = sftp.download_to(remote, local, progress).await?;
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

    /// Mengirim isi `local` kalau berubah. Setelah gagal, keadaannya tidak berubah dan bisa dicoba lagi.
    pub async fn upload(
        &mut self,
        sftp: &Sftp,
        local: &Path,
        remote: &str,
        cancelled: &CancellationToken,
    ) -> Result<Uploaded, SftpError> {
        let content = read(local).await?;
        let fingerprint = fingerprint(&content);
        if fingerprint == self.local {
            return Ok(Uploaded::Unchanged);
        }
        let converted = (self.lf && has_byte_lines(&content))
            .then(|| to_lf(&content))
            .flatten();
        let sent = converted.as_deref().unwrap_or(&content);
        let version = sftp
            .upload_content(sent, local, remote, self.version, cancelled)
            .await?;
        self.version = Some(version);
        self.local = fingerprint;
        Ok(Uploaded::Done {
            bytes: version.size,
            line_endings: converted.is_some(),
        })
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
    fn crlf_menjadi_lf_tanpa_mengubah_yang_lain() {
        assert_eq!(to_lf(b"a\r\nb\n").as_deref(), Some(&b"a\nb\n"[..]));
        assert_eq!(to_lf(b"a\r\r\nb\r").as_deref(), Some(&b"a\r\nb\r"[..]));
        assert_eq!(to_lf(b"a\rb\n"), None);
        assert_eq!(to_lf(b""), None);
    }

    #[test]
    fn teks_dan_biner_dibedakan() {
        assert!(is_text(b"") && is_text("é\n".as_bytes()) && is_text(b"\xff\xfea\0"));
        assert!(!is_text(b"\x7fELF\x02\x01\0"));
        assert!(has_byte_lines(b"a\r\n") && !has_byte_lines(b"\xff\xfe\r\n"));
    }
}
