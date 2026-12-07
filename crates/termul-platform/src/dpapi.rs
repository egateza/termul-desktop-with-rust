//! Pembungkus key lewat Windows DPAPI (scope user saat ini), kompatibel dengan `vault.bin.dpapi` milik versi Java.

use zeroize::Zeroizing;

#[derive(Debug, thiserror::Error)]
pub enum DpapiError {
    #[error("DPAPI hanya ada di Windows")]
    Unsupported,
    #[error("Windows gagal memproses data DPAPI")]
    Failed,
}

/// Hasilnya aman ditulis ke disk dan hanya bisa dibuka akun Windows yang sama.
#[cfg(windows)]
pub fn protect(data: &[u8]) -> Result<Vec<u8>, DpapiError> {
    windows_impl::protect(data)
}

#[cfg(windows)]
pub fn unprotect(blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, DpapiError> {
    windows_impl::unprotect(blob)
}

#[cfg(not(windows))]
pub fn protect(_data: &[u8]) -> Result<Vec<u8>, DpapiError> {
    Err(DpapiError::Unsupported)
}

#[cfg(not(windows))]
pub fn unprotect(_blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, DpapiError> {
    Err(DpapiError::Unsupported)
}

#[cfg(windows)]
mod windows_impl {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };
    use windows::core::w;
    use zeroize::{Zeroize, Zeroizing};

    use super::DpapiError;

    /// Bagian dari format vault: nama lama aplikasi tidak boleh diganti, supaya blob yang ada tetap terbuka.
    const ENTROPY: &[u8] = b"MyTerm-vault-dek-v1";

    pub fn protect(data: &[u8]) -> Result<Vec<u8>, DpapiError> {
        let mut output = Output::default();
        // SAFETY: semua blob input hidup selama panggilan, dan output diisi Windows lalu dibebaskan oleh Output.
        unsafe {
            CryptProtectData(
                &input(data)?,
                w!("TermUL"),
                Some(&input(ENTROPY)?),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &raw mut output.0,
            )
        }
        .map_err(|_| DpapiError::Failed)?;
        Ok(output.bytes().to_vec())
    }

    pub fn unprotect(blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, DpapiError> {
        let mut output = Output::default();
        // SAFETY: sama seperti di protect.
        unsafe {
            CryptUnprotectData(
                &input(blob)?,
                None,
                Some(&input(ENTROPY)?),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &raw mut output.0,
            )
        }
        .map_err(|_| DpapiError::Failed)?;
        Ok(Zeroizing::new(output.bytes().to_vec()))
    }

    fn input(bytes: &[u8]) -> Result<CRYPT_INTEGER_BLOB, DpapiError> {
        Ok(CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(bytes.len()).map_err(|_| DpapiError::Failed)?,
            // Windows tidak menulis ke blob input.
            pbData: bytes.as_ptr().cast_mut(),
        })
    }

    /// Buffer yang dialokasikan Windows. Di-zero sebelum dibebaskan karena bisa berisi key.
    #[derive(Default)]
    struct Output(CRYPT_INTEGER_BLOB);

    impl Output {
        fn bytes(&mut self) -> &mut [u8] {
            if self.0.pbData.is_null() {
                return &mut [];
            }
            // SAFETY: Windows mengisi pbData dengan cbData byte, dan pointer ini hanya dipegang nilai ini.
            unsafe { std::slice::from_raw_parts_mut(self.0.pbData, self.0.cbData as usize) }
        }
    }

    impl Drop for Output {
        fn drop(&mut self) {
            self.bytes().zeroize();
            // SAFETY: buffer DPAPI memang dibebaskan pemanggil dengan LocalFree; pointer null diabaikan.
            unsafe { LocalFree(Some(HLOCAL(self.0.pbData.cast()))) };
        }
    }
}

#[cfg(windows)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_kembali_utuh_dan_blob_yang_diubah_ditolak() {
        let key = [7; 32];
        let mut blob = protect(&key).unwrap();

        assert!(!blob.windows(key.len()).any(|part| part == key));
        assert_eq!(*unprotect(&blob).unwrap(), key);

        *blob.last_mut().unwrap() ^= 1;
        assert!(unprotect(&blob).is_err());
        assert!(unprotect(b"").is_err());
    }
}
