//! Membaca teks dari clipboard, untuk klik kanan "tempel" di terminal. Dibaca di sini, bukan lewat
//! `navigator.clipboard.readText()`, karena WebView2 menanyakan izin membaca clipboard ke user setiap kali.

/// Paling banyak 1 juta karakter UTF-16 (2 MiB); yang lebih besar bukan teks untuk ditempel ke terminal.
pub const MAX_UNITS: usize = 1 << 20;

#[derive(Debug, thiserror::Error)]
pub enum ClipboardError {
    #[error("Clipboard sedang dipakai program lain. Coba lagi")]
    Busy,
    #[error("Teks di clipboard terlalu besar untuk ditempel")]
    TooLarge,
    #[error("Membaca clipboard belum didukung di OS ini")]
    Unsupported,
}

/// Teks UTF-16 dari clipboard sampai NUL pertama.
#[cfg_attr(not(windows), allow(dead_code))]
fn utf16_text(units: &[u16]) -> String {
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// Teks di clipboard, atau `None` kalau isinya bukan teks. Blocking sebentar kalau clipboard sedang dibuka program lain.
#[cfg(windows)]
pub fn text() -> Result<Option<String>, ClipboardError> {
    use std::time::Duration;
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows::Win32::System::Ole::CF_UNICODETEXT;

    /// Clipboard harus ditutup lagi di semua jalur keluar.
    struct Opened;
    impl Drop for Opened {
        fn drop(&mut self) {
            // SAFETY: hanya dibuat setelah OpenClipboard berhasil di thread ini.
            let _ = unsafe { CloseClipboard() };
        }
    }

    let format = u32::from(CF_UNICODETEXT.0);
    // SAFETY: hanya memeriksa format yang tersedia, tanpa pointer.
    if unsafe { IsClipboardFormatAvailable(format) }.is_err() {
        return Ok(None);
    }
    // Program lain (misalnya pengelola clipboard) bisa sedang membukanya; Windows tidak menyediakan cara menunggu.
    let mut opened = None;
    for _ in 0..10 {
        // SAFETY: tanpa window pemilik; ditutup oleh `Opened` saat keluar dari fungsi ini.
        if unsafe { OpenClipboard(None) }.is_ok() {
            opened = Some(Opened);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let Some(_opened) = opened else {
        return Err(ClipboardError::Busy);
    };
    // SAFETY: clipboard sedang dibuka thread ini; handle-nya milik clipboard dan tidak dibebaskan di sini.
    let Ok(handle) = (unsafe { GetClipboardData(format) }) else {
        return Ok(None);
    };
    let global = HGLOBAL(handle.0);
    // SAFETY: `global` handle memori dari clipboard yang masih terbuka.
    let units = unsafe { GlobalSize(global) } / 2;
    if units > MAX_UNITS {
        return Err(ClipboardError::TooLarge);
    }
    // SAFETY: seperti di atas; hasilnya null kalau gagal dikunci.
    let pointer = unsafe { GlobalLock(global) }.cast::<u16>();
    if pointer.is_null() {
        return Ok(None);
    }
    // SAFETY: memorinya terkunci dan berukuran `GlobalSize` byte, jadi `units` karakter UTF-16 bisa dibaca; datanya
    // disalin sebelum dibuka kuncinya.
    let text = utf16_text(unsafe { std::slice::from_raw_parts(pointer, units) });
    // SAFETY: membuka kunci dari GlobalLock di atas. Gagal berarti kuncinya sudah lepas, dan tidak ada yang perlu
    // dilakukan.
    let _ = unsafe { GlobalUnlock(global) };
    Ok(Some(text))
}

/// Belum didukung.
#[cfg(not(windows))]
pub fn text() -> Result<Option<String>, ClipboardError> {
    Err(ClipboardError::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teks_berhenti_di_nul_pertama() {
        let units: Vec<u16> = "ls -la\0sisa".encode_utf16().collect();
        assert_eq!(utf16_text(&units), "ls -la");
    }

    #[test]
    fn tanpa_nul_seluruhnya_dipakai() {
        let units: Vec<u16> = "echo ✓".encode_utf16().collect();
        assert_eq!(utf16_text(&units), "echo ✓");
    }
}
