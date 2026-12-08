//! Gambar latar terminal dari disk. Isinya dikirim ke UI, jadi yang bukan gambar tidak pernah dibaca sampai habis atau
//! dikembalikan: path-nya berasal dari config, yang juga bisa diubah lewat UI.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

/// Jauh di atas foto wallpaper biasa, supaya file yang salah pilih tidak dimuat seluruhnya.
pub const MAX_IMAGE_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    #[error("File gambar latar tidak ditemukan: {0}")]
    NotFound(String),
    #[error("File gambar latar terlalu besar (paling besar 32 MB)")]
    TooLarge,
    #[error("File ini bukan gambar PNG, JPEG, WebP, GIF, atau BMP")]
    NotImage,
    #[error("File gambar latar gagal dibaca: {0}")]
    Read(#[source] io::Error),
}

/// Jenis gambar dari beberapa byte pertamanya. `None` kalau bukan gambar yang didukung.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("image/gif"),
        [b'B', b'M', ..] => Some("image/bmp"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

/// Isi file gambar, setelah memastikan ukurannya wajar dan isinya memang gambar.
pub fn read_image(path: &Path) -> Result<Vec<u8>, ImageError> {
    let shown = || path.display().to_string();
    let metadata = fs::metadata(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => ImageError::NotFound(shown()),
        _ => ImageError::Read(error),
    })?;
    if !metadata.is_file() {
        return Err(ImageError::NotFound(shown()));
    }
    if metadata.len() > MAX_IMAGE_BYTES {
        return Err(ImageError::TooLarge);
    }
    let mut file = File::open(path).map_err(ImageError::Read)?;
    let mut header = [0u8; 12];
    let read = file.read(&mut header).map_err(ImageError::Read)?;
    if sniff(&header[..read]).is_none() {
        return Err(ImageError::NotImage);
    }
    let mut bytes = header[..read].to_vec();
    // Batasnya diperiksa lagi saat membaca, kalau file-nya membesar setelah metadata dibaca.
    file.take(MAX_IMAGE_BYTES)
        .read_to_end(&mut bytes)
        .map_err(ImageError::Read)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];

    #[test]
    fn jenis_gambar_dikenali_dari_isinya() {
        assert_eq!(sniff(PNG), Some("image/png"));
        assert_eq!(sniff(&[0xff, 0xd8, 0xff, 0xe0]), Some("image/jpeg"));
        assert_eq!(sniff(b"GIF89a"), Some("image/gif"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(sniff(b"BM\0\0"), Some("image/bmp"));
        assert_eq!(sniff(b"<svg xmlns="), None, "SVG bisa berisi script");
        assert_eq!(sniff(b"-----BEGIN OPENSSH PRIVATE KEY"), None);
        assert_eq!(sniff(b""), None);
    }

    #[test]
    fn hanya_gambar_yang_dibaca() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("latar.png");
        fs::write(&image, PNG).unwrap();
        let key = dir.path().join("id_ed25519");
        fs::write(&key, "-----BEGIN OPENSSH PRIVATE KEY-----").unwrap();

        assert_eq!(read_image(&image).unwrap(), PNG);
        assert!(matches!(read_image(&key), Err(ImageError::NotImage)));
        assert!(matches!(
            read_image(dir.path()),
            Err(ImageError::NotFound(_))
        ));
        let missing = dir.path().join("hilang.png");
        assert!(matches!(read_image(&missing), Err(ImageError::NotFound(_))));
    }
}
