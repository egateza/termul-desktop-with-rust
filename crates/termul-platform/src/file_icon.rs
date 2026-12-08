//! Ikon jenis file dari OS, sama dengan yang ditampilkan pengelola file. Untuk file dari server hanya ekstensinya yang
//! dipakai: file-nya sendiri tidak dibaca, jadi tidak ada kode pembuat ikon milik file itu yang ikut berjalan.

use std::ffi::OsString;
use std::io;
use std::path::Path;

/// Ekstensi yang ditanyakan ke OS: huruf kecil, angka, `-`, dan `_`, paling panjang 16 karakter.
pub fn is_valid_extension(extension: &str) -> bool {
    (1..=16).contains(&extension.len())
        && extension.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
}

/// PNG ikon untuk file berekstensi `extension`, kira-kira `size` px. `None` kalau OS tidak memberinya.
pub fn png(extension: &str, size: u32) -> io::Result<Option<Vec<u8>>> {
    if !is_valid_extension(extension) {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    let pixels = pixels(OsString::from(format!(".{extension}")), false, size)?;
    Ok(pixels.map(|(width, height, rgba)| encode_png(width, height, &rgba)))
}

/// PNG ikon program di komputer ini, misalnya editor pilihan user.
pub fn program_png(program: &Path, size: u32) -> io::Result<Option<Vec<u8>>> {
    if !program.is_absolute() || !program.is_file() {
        return Err(io::Error::from(io::ErrorKind::NotFound));
    }
    let pixels = pixels(program.as_os_str().to_owned(), true, size)?;
    Ok(pixels.map(|(width, height, rgba)| encode_png(width, height, &rgba)))
}

#[cfg(windows)]
fn pixels(name: OsString, real: bool, size: u32) -> io::Result<Option<(u32, u32, Vec<u8>)>> {
    use std::sync::{Mutex, PoisonError};

    /// Di dalam aplikasi, SHGetFileInfo yang dipanggil bersamaan dari beberapa thread tidak memberi ikon.
    static TURN: Mutex<()> = Mutex::new(());

    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    // SHGetFileInfo butuh COM, di thread yang apartment-nya milik kita sendiri.
    std::thread::scope(|scope| {
        scope
            .spawn(|| windows_impl::pixels(&name, real, size))
            .join()
    })
    .map_err(|_| io::Error::other("thread berhenti"))?
}

#[cfg(not(windows))]
fn pixels(_name: OsString, _real: bool, _size: u32) -> io::Result<Option<(u32, u32, Vec<u8>)>> {
    Ok(None)
}

#[cfg(windows)]
pub(crate) mod windows_impl {
    use std::io;

    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC,
        GetDIBits, GetObjectW, HBITMAP, HGDIOBJ, ReleaseDC,
    };
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    use windows::Win32::UI::Shell::{
        SHFILEINFOW, SHGFI_FLAGS, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SMALLICON,
        SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};
    use windows::core::HSTRING;

    use std::ffi::OsStr;

    /// `real`: `name` adalah file yang ada, bukan hanya ekstensi.
    pub fn pixels(name: &OsStr, real: bool, size: u32) -> io::Result<Option<(u32, u32, Vec<u8>)>> {
        // SAFETY: thread ini baru dibuat dan belum memakai COM.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .map_err(io::Error::other)?;
        let result = icon(name, real, size);
        // SAFETY: pasangan CoInitializeEx yang berhasil, di thread yang sama.
        unsafe { CoUninitialize() };
        result
    }

    fn icon(name: &OsStr, real: bool, size: u32) -> io::Result<Option<(u32, u32, Vec<u8>)>> {
        let name = HSTRING::from(name);
        let mut info = SHFILEINFOW::default();
        let which = if size > 16 {
            SHGFI_LARGEICON
        } else {
            SHGFI_SMALLICON
        };
        let only_type = if real {
            SHGFI_FLAGS(0)
        } else {
            SHGFI_USEFILEATTRIBUTES
        };
        // SAFETY: info hidup selama panggilan dan ukurannya diberikan. Dengan USEFILEATTRIBUTES, tidak ada file yang dibuka.
        let found = unsafe {
            SHGetFileInfoW(
                &name,
                FILE_ATTRIBUTE_NORMAL,
                Some(&raw mut info),
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | only_type | which,
            )
        };
        if found == 0 || info.hIcon.is_invalid() {
            return Ok(None);
        }
        let pixels = read(info.hIcon);
        // SAFETY: ikon ini dibuat SHGetFileInfoW untuk kita dan tidak dipakai lagi.
        let _ = unsafe { DestroyIcon(info.hIcon) };
        pixels
    }

    /// Bitmap ikon sebagai RGBA, baris teratas lebih dulu.
    pub(crate) fn read(icon: HICON) -> io::Result<Option<(u32, u32, Vec<u8>)>> {
        let mut parts = ICONINFO::default();
        // SAFETY: icon sah; kedua bitmap yang dibuatnya dibebaskan di bawah.
        unsafe { GetIconInfo(icon, &raw mut parts) }.map_err(io::Error::other)?;
        let result = (|| {
            if parts.hbmColor.is_invalid() {
                return Ok(None); // Ikon hitam putih dari zaman dulu.
            }
            let (width, height) = size_of_bitmap(parts.hbmColor)?;
            let mut pixels = bits(parts.hbmColor, width, height)?;
            // Ikon lama tidak punya alpha: bagian yang transparan ditandai mask.
            if pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0) {
                let mask = bits(parts.hbmMask, width, height)?;
                for (pixel, mask) in pixels
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(mask.as_chunks::<4>().0)
                {
                    pixel[3] = if mask[0] == 0 { 255 } else { 0 };
                }
            }
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2); // BGRA menjadi RGBA.
            }
            Ok(Some((width, height, pixels)))
        })();
        // SAFETY: kedua bitmap milik ICONINFO ini dan tidak dipakai lagi.
        unsafe {
            let _ = DeleteObject(HGDIOBJ::from(parts.hbmColor));
            let _ = DeleteObject(HGDIOBJ::from(parts.hbmMask));
        }
        result
    }

    fn size_of_bitmap(bitmap: HBITMAP) -> io::Result<(u32, u32)> {
        let mut found = BITMAP::default();
        // SAFETY: found hidup selama panggilan dan ukurannya diberikan.
        let copied = unsafe {
            GetObjectW(
                HGDIOBJ::from(bitmap),
                size_of::<BITMAP>() as i32,
                Some((&raw mut found).cast()),
            )
        };
        let width = u32::try_from(found.bmWidth).unwrap_or(0);
        let height = u32::try_from(found.bmHeight).unwrap_or(0);
        if copied == 0 || width == 0 || height == 0 || width > 256 || height > 256 {
            return Err(io::Error::other("ukuran ikon tidak wajar"));
        }
        Ok((width, height))
    }

    /// 32 bit per piksel, BGRA, baris teratas lebih dulu.
    fn bits(bitmap: HBITMAP, width: u32, height: u32) -> io::Result<Vec<u8>> {
        let mut header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        // SAFETY: DC layar dilepas lagi di bawah. Buffer cukup untuk `height` baris berukuran 32 bit per piksel.
        let lines = unsafe {
            let screen = GetDC(None);
            let lines = GetDIBits(
                screen,
                bitmap,
                0,
                height,
                Some(pixels.as_mut_ptr().cast()),
                &raw mut header,
                DIB_RGB_COLORS,
            );
            ReleaseDC(None, screen);
            lines
        };
        if lines != height as i32 {
            return Err(io::Error::other("bitmap ikon tidak terbaca"));
        }
        Ok(pixels)
    }
}

/// PNG tanpa kompresi. Ikonnya kecil, jadi tidak perlu library.
pub(crate) fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(rgba.len() + height as usize);
    for row in rgba.chunks_exact(width as usize * 4) {
        raw.push(0); // Tanpa filter.
        raw.extend_from_slice(row);
    }
    let mut zlib = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65_535).peekable();
    while let Some(block) = blocks.next() {
        zlib.push(u8::from(blocks.peek().is_none()));
        let length = block.len() as u16;
        zlib.extend_from_slice(&length.to_le_bytes());
        zlib.extend_from_slice(&(!length).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    if raw.is_empty() {
        zlib.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]); // 8 bit, RGBA.

    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, data) in [
        (b"IHDR", &header[..]),
        (b"IDAT", &zlib[..]),
        (b"IEND", &[][..]),
    ] {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = png.len();
        png.extend_from_slice(kind);
        png.extend_from_slice(data);
        let crc = crc32(&png[start..]);
        png.extend_from_slice(&crc.to_be_bytes());
    }
    png
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + u32::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    b << 16 | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                crc >> 1 ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hanya_ekstensi_sederhana_yang_ditanyakan() {
        for good in ["txt", "tar-gz", "7z", "a_b"] {
            assert!(is_valid_extension(good), "{good}");
        }
        for bad in [
            "",
            "TXT",
            ".txt",
            "a b",
            "a\\b",
            "a.b",
            "ab:c",
            "abcdefghijklmnopq",
        ] {
            assert!(!is_valid_extension(bad), "{bad}");
            assert!(png(bad, 32).is_err(), "{bad}");
        }
    }

    #[test]
    fn png_bisa_dibaca_dengan_checksum_yang_benar() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
        let png = encode_png(2, 1, &[255, 0, 0, 255, 0, 0, 255, 128]);
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n") && png.ends_with(&[0xae, 0x42, 0x60, 0x82]));
        assert_eq!(&png[16..24], &[0, 0, 0, 2, 0, 0, 0, 1]);
    }

    #[cfg(windows)]
    #[test]
    fn ikon_jenis_file_dari_windows() {
        let png = png("txt", 32).unwrap().unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert!(png.len() > 1000);
    }
}
