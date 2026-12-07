//! Alasan sebuah host key tidak diterima. Tidak ada jalan untuk menerima semua key.

use russh::keys::PublicKey;

use crate::known_hosts::fingerprint;

/// Host key yang dikirim server, untuk ditampilkan ke user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostKeyInfo {
    /// Host seperti yang ditulis di profil.
    pub host: String,
    pub port: u16,
    /// Tipe key, misalnya `ssh-ed25519`.
    pub algorithm: String,
    /// Fingerprint berformat `SHA256:...`.
    pub fingerprint: String,
}

impl HostKeyInfo {
    pub(crate) fn new(host: &str, port: u16, key: &PublicKey) -> Self {
        Self {
            host: host.to_owned(),
            port,
            algorithm: key.algorithm().to_string(),
            fingerprint: fingerprint(key),
        }
    }

    pub fn host_label(&self) -> String {
        if self.port == 22 {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

/// Koneksi selalu dihentikan. Tidak satu pun bisa dilewati dari UI.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HostKeyRejection {
    /// Host sudah dikenal tetapi key-nya berbeda.
    #[error(
        "HOST KEY {} BERUBAH, koneksi ditolak. Tersimpan: {}. Dikirim server: {} {}",
        presented.host_label(), known_fingerprints.join(", "), presented.algorithm, presented.fingerprint
    )]
    Changed {
        presented: HostKeyInfo,
        known_fingerprints: Vec<String>,
    },
    /// Key ini ditandai `@revoked` untuk host tersebut.
    #[error("Host key {} sudah dicabut, koneksi ditolak: {}", .0.host_label(), .0.fingerprint)]
    Revoked(HostKeyInfo),
    /// Host baru yang tidak dikonfirmasi user.
    #[error("Host key {} tidak dipercaya, koneksi dibatalkan", .0.host_label())]
    RejectedByUser(HostKeyInfo),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(port: u16) -> HostKeyInfo {
        HostKeyInfo {
            host: "server.example".into(),
            port,
            algorithm: "ssh-ed25519".into(),
            fingerprint: "SHA256:baru".into(),
        }
    }

    #[test]
    fn label_menyebut_port_kalau_bukan_22() {
        assert_eq!(info(22).host_label(), "server.example");
        assert_eq!(info(2222).host_label(), "server.example:2222");
    }

    #[test]
    fn pesan_key_berubah_menyebut_fingerprint_lama_dan_baru() {
        let message = HostKeyRejection::Changed {
            presented: info(22),
            known_fingerprints: vec!["SHA256:lama".into()],
        }
        .to_string();

        assert!(message.contains("SHA256:lama") && message.contains("SHA256:baru"));
    }
}
