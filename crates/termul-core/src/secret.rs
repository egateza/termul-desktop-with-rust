//! Pembungkus secret di memory.

use std::fmt;

use zeroize::Zeroizing;

/// Byte rahasia (password, passphrase, key) yang di-zero saat di-drop.
///
/// Sengaja tanpa `Clone`, `Display`, dan `Serialize`, supaya tidak tersalin, tercetak, atau terkirim lewat IPC tanpa
/// disadari. Isinya hanya bisa dibaca lewat [`Secret::expose`].
pub struct Secret(Zeroizing<Vec<u8>>);

impl Secret {
    /// Mengambil alih `bytes` tanpa menyalinnya.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(Zeroizing::new(bytes))
    }

    /// Isi secret. Jangan disalin ke `String`, log, atau pesan error.
    pub fn expose(&self) -> &[u8] {
        &self.0
    }

    /// Untuk mengisi buffer yang panjangnya sudah tetap, misalnya hasil penurunan key.
    pub fn expose_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Salinan dengan satu byte tambahan di akhir, misalnya `\r` untuk inject ke terminal.
    pub fn with_suffix(&self, suffix: u8) -> Self {
        // Kapasitas pas sejak awal: realokasi akan meninggalkan salinan yang tidak di-zero.
        let mut bytes = Vec::with_capacity(self.0.len() + 1);
        bytes.extend_from_slice(&self.0);
        bytes.push(suffix);
        Self::new(bytes)
    }
}

impl From<Zeroizing<Vec<u8>>> for Secret {
    fn from(bytes: Zeroizing<Vec<u8>>) -> Self {
        Self(bytes)
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_tidak_menampilkan_isi() {
        let secret = Secret::new(b"palsu".to_vec());

        assert_eq!(format!("{secret:?}"), "Secret(***)");
    }

    #[test]
    fn suffix_ditambahkan_tanpa_mengubah_asalnya() {
        let secret = Secret::new(b"palsu".to_vec());

        assert_eq!(secret.with_suffix(b'\r').expose(), b"palsu\r");
        assert_eq!(secret.expose(), b"palsu");
    }
}
