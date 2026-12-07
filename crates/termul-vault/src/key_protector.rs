use termul_core::Secret;

#[derive(Debug, thiserror::Error)]
pub enum KeyProtectorError {
    #[error("Proteksi key dari OS tidak tersedia")]
    Unavailable,
    #[error("OS gagal memproses key vault")]
    Failed,
}

/// Pembungkus key yang terikat OS untuk opsi "Ingat di PC ini".
///
/// Crate ini tidak bergantung pada `termul-platform`. Implementasi per OS disambungkan di `apps/desktop`.
pub trait KeyProtector: Send + Sync {
    fn is_available(&self) -> bool;

    /// Menghasilkan blob terproteksi yang aman ditulis ke disk.
    fn protect(&self, key: &Secret) -> Result<Vec<u8>, KeyProtectorError>;

    fn unprotect(&self, blob: &[u8]) -> Result<Secret, KeyProtectorError>;

    /// Akhiran file blob di samping `vault.bin`. Berbeda per OS supaya blob dari OS lain tidak pernah dicoba dibuka.
    fn blob_suffix(&self) -> &'static str;

    /// Menghapus key yang disimpan OS di luar file blob. Dipanggil saat opsi dimatikan.
    fn discard(&self) -> Result<(), KeyProtectorError> {
        Ok(())
    }
}

/// Fallback aman: tidak pernah menyimpan key, jadi vault selalu meminta master password.
#[derive(Debug, Default)]
pub struct UnavailableKeyProtector;

impl KeyProtector for UnavailableKeyProtector {
    fn is_available(&self) -> bool {
        false
    }

    fn protect(&self, _key: &Secret) -> Result<Vec<u8>, KeyProtectorError> {
        Err(KeyProtectorError::Unavailable)
    }

    fn unprotect(&self, _blob: &[u8]) -> Result<Secret, KeyProtectorError> {
        Err(KeyProtectorError::Unavailable)
    }

    fn blob_suffix(&self) -> &'static str {
        ".unavailable"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_menolak_menyimpan_dan_membuka_key() {
        let protector = UnavailableKeyProtector;
        let key = Secret::new(vec![7; 32]);

        assert!(!protector.is_available());
        assert!(matches!(
            protector.protect(&key),
            Err(KeyProtectorError::Unavailable)
        ));
        assert!(matches!(
            protector.unprotect(b"blob"),
            Err(KeyProtectorError::Unavailable)
        ));
    }
}
