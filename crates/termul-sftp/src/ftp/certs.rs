//! Sertifikat FTPS yang dipercaya user (TOFU), untuk server yang sertifikatnya tidak lolos validasi OS, misalnya
//! self-signed. Satu baris per server: `host port SHA256:<base64>`, sama dengan `ftps_known_certs` versi Java.
//! Sertifikat yang lolos validasi tidak dicatat, supaya pergantian sertifikat resmi tidak memutus koneksi.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use base64::Engine;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use sha2::{Digest, Sha256};
use termul_core::files::write_atomic;

const HEADER: &str = "# TermUL: sertifikat FTPS yang dipercaya (host port fingerprint)";
/// File ini ditulis aplikasi sendiri; yang jauh lebih besar bukan file ini.
const MAX_FILE: u64 = 1024 * 1024;

/// `SHA256:<base64 tanpa padding>` dari isi DER sertifikat, seperti fingerprint host key OpenSSH.
pub fn fingerprint(der: &[u8]) -> String {
    format!("SHA256:{}", STANDARD_NO_PAD.encode(Sha256::digest(der)))
}

/// Bentuk `AB:CD:...` seperti `openssl x509 -fingerprint -sha256`, untuk dicocokkan dengan yang ditunjukkan admin server.
pub fn fingerprint_hex(der: &[u8]) -> String {
    let digest = Sha256::digest(der);
    let pairs: Vec<_> = digest.iter().map(|byte| format!("{byte:02X}")).collect();
    pairs.join(":")
}

#[derive(Debug, thiserror::Error)]
pub enum CertsError {
    #[error("Daftar sertifikat FTPS gagal dibaca: {0}")]
    Read(#[source] io::Error),
    #[error("Daftar sertifikat FTPS gagal disimpan: {0}")]
    Write(#[source] io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    host: String,
    port: u16,
    fingerprint: String,
}

/// Isi file dibaca ulang setiap kali, jadi perubahan dari proses lain langsung terlihat.
pub struct KnownCerts {
    path: PathBuf,
    writing: Mutex<()>,
}

impl KnownCerts {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            writing: Mutex::default(),
        }
    }

    /// Fingerprint yang dipercaya untuk server ini.
    pub fn find(&self, host: &str, port: u16) -> Result<Option<String>, CertsError> {
        let host = normalize(host);
        let entries = self.entries()?;
        let found = entries
            .into_iter()
            .find(|entry| entry.host == host && entry.port == port);
        Ok(found.map(|entry| entry.fingerprint))
    }

    /// Mencatat, atau mengganti, sertifikat yang dipercaya untuk server ini.
    pub fn trust(&self, host: &str, port: u16, fingerprint: &str) -> Result<(), CertsError> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let host = normalize(host);
        let mut entries = self.entries()?;
        entries.retain(|entry| !(entry.host == host && entry.port == port));
        entries.push(Entry {
            host,
            port,
            fingerprint: fingerprint.to_owned(),
        });
        self.write(&entries)
    }

    /// `true` kalau ada yang dihapus.
    pub fn forget(&self, host: &str, port: u16) -> Result<bool, CertsError> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let host = normalize(host);
        let mut entries = self.entries()?;
        let before = entries.len();
        entries.retain(|entry| !(entry.host == host && entry.port == port));
        if entries.len() == before {
            return Ok(false);
        }
        self.write(&entries).map(|()| true)
    }

    fn entries(&self) -> Result<Vec<Entry>, CertsError> {
        let size = match fs::metadata(&self.path) {
            Ok(found) => found.len(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(CertsError::Read(error)),
        };
        if size > MAX_FILE {
            return Err(CertsError::Read(io::ErrorKind::FileTooLarge.into()));
        }
        let text = fs::read_to_string(&self.path).map_err(CertsError::Read)?;
        Ok(text.lines().filter_map(parse).collect())
    }

    fn write(&self, entries: &[Entry]) -> Result<(), CertsError> {
        let mut text = format!("{HEADER}\n");
        for entry in entries {
            text.push_str(&format!(
                "{} {} {}\n",
                entry.host, entry.port, entry.fingerprint
            ));
        }
        write_atomic(&self.path, text.as_bytes()).map_err(CertsError::Write)
    }
}

fn normalize(host: &str) -> String {
    host.trim().to_lowercase()
}

fn parse(line: &str) -> Option<Entry> {
    let line = line.trim();
    if line.starts_with('#') {
        return None;
    }
    let mut parts = line.split_whitespace();
    let (host, port, fingerprint) = (parts.next()?, parts.next()?, parts.next()?);
    let port = port.parse().ok().filter(|port| *port > 0)?;
    (parts.next().is_none() && fingerprint.starts_with("SHA256:")).then(|| Entry {
        host: normalize(host),
        port,
        fingerprint: fingerprint.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn certs() -> (tempfile::TempDir, KnownCerts) {
        let directory = tempfile::tempdir().unwrap_or_else(|error| panic!("{error}"));
        let certs = KnownCerts::new(directory.path().join("ftps_known_certs"));
        (directory, certs)
    }

    #[test]
    fn catat_cari_ganti_lupakan() {
        let (_directory, certs) = certs();
        let found = |host, port| {
            certs
                .find(host, port)
                .unwrap_or_else(|error| panic!("{error}"))
        };
        assert_eq!(found("ftp.contoh", 21), None);

        for (port, fingerprint) in [(21, "SHA256:aaa"), (990, "SHA256:bbb"), (21, "SHA256:ccc")] {
            certs
                .trust("FTP.Contoh ", port, fingerprint)
                .unwrap_or_else(|error| panic!("{error}"));
        }
        assert_eq!(found("ftp.contoh", 21).as_deref(), Some("SHA256:ccc"));
        assert_eq!(found("ftp.contoh", 990).as_deref(), Some("SHA256:bbb"));

        assert!(
            certs
                .forget("ftp.contoh", 21)
                .unwrap_or_else(|error| panic!("{error}"))
        );
        assert!(
            !certs
                .forget("ftp.contoh", 21)
                .unwrap_or_else(|error| panic!("{error}"))
        );
        assert_eq!(found("ftp.contoh", 21), None);
    }

    #[test]
    fn file_versi_java_terbaca_dan_baris_rusak_dilewati() {
        let (_directory, certs) = certs();
        let java = "# komentar\nhost.ok 21 SHA256:aaa\nrusak\nhost.x 70000 SHA256:b\nhost.y 21 MD5:c\n[::1] 990 SHA256:d\n";
        fs::write(&certs.path, java).unwrap_or_else(|error| panic!("{error}"));
        let entries = certs.entries().unwrap_or_else(|error| panic!("{error}"));
        let hosts: Vec<_> = entries.iter().map(|entry| entry.host.as_str()).collect();
        assert_eq!(hosts, ["host.ok", "[::1]"]);
    }

    #[test]
    fn fingerprint_seperti_openssh_dan_openssl() {
        assert_eq!(
            fingerprint(b""),
            "SHA256:47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU"
        );
        assert!(fingerprint_hex(b"").starts_with("E3:B0:C4:42:"));
    }
}
