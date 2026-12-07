//! Hasil verifikasi host key. Tidak ada varian "terima semua".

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
    pub fn host_label(&self) -> String {
        if self.port == 22 {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostKeyVerdict {
    /// Cocok dengan `known_hosts`, atau host baru yang dikonfirmasi user (TOFU).
    Trusted {
        presented: HostKeyInfo,
        newly_added: bool,
    },
    /// Host sudah dikenal tetapi key-nya berbeda. Selalu ditolak.
    Changed {
        presented: HostKeyInfo,
        known_fingerprints: Vec<String>,
    },
    /// Host baru yang ditolak user, atau tidak ada UI untuk konfirmasi.
    RejectedByUser { presented: HostKeyInfo },
}

impl HostKeyVerdict {
    /// Koneksi hanya boleh dilanjutkan kalau nilainya `true`.
    pub const fn is_trusted(&self) -> bool {
        matches!(self, Self::Trusted { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(port: u16) -> HostKeyInfo {
        HostKeyInfo {
            host: "server.example".into(),
            port,
            algorithm: "ssh-ed25519".into(),
            fingerprint: "SHA256:palsu".into(),
        }
    }

    #[test]
    fn label_menyebut_port_kalau_bukan_22() {
        assert_eq!(info(22).host_label(), "server.example");
        assert_eq!(info(2222).host_label(), "server.example:2222");
    }

    #[test]
    fn key_berubah_dan_host_yang_ditolak_tidak_dipercaya() {
        let trusted = HostKeyVerdict::Trusted {
            presented: info(22),
            newly_added: false,
        };
        let changed = HostKeyVerdict::Changed {
            presented: info(22),
            known_fingerprints: vec!["SHA256:lama".into()],
        };
        let rejected = HostKeyVerdict::RejectedByUser {
            presented: info(22),
        };

        assert!(trusted.is_trusted());
        assert!(!changed.is_trusted());
        assert!(!rejected.is_trusted());
    }
}
