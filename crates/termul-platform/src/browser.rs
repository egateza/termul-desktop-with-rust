//! Membuka halaman web di browser bawaan OS.

use std::ffi::OsStr;
use std::io;

/// Hanya `https://`, karena OS juga mau membuka file dan program lewat jalan yang sama.
pub fn open(url: &str) -> io::Result<()> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-._~:/?#=&%+".contains(c);
    if !url.starts_with("https://") || !url.chars().all(plain) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "alamatnya tidak diizinkan",
        ));
    }
    launch(OsStr::new(url))
}

/// Pemanggil memastikan `target` aman: OS juga menjalankan program lewat fungsi ini.
#[cfg(windows)]
pub(crate) fn launch(target: &OsStr) -> io::Result<()> {
    use windows::Win32::Foundation::GetLastError;
    use windows::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, w};

    let target = HSTRING::from(target);
    // Sebagian browser didaftarkan lewat extension shell yang butuh apartment COM sendiri.
    let run = move || {
        // SAFETY: thread ini baru dibuat dan belum memakai COM.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.ok()?;
        // SAFETY: semua string berakhir dengan nol dan hidup sampai panggilan selesai.
        let code = unsafe { ShellExecuteW(None, w!("open"), &target, None, None, SW_SHOWNORMAL) };
        // Nilai di atas 32 berarti berhasil. Kode error dibaca sebelum panggilan lain mengubahnya.
        let result = if code.0 as usize > 32 {
            Ok(())
        } else {
            // SAFETY: tanpa syarat.
            Err(windows::core::Error::from(unsafe { GetLastError() }))
        };
        // SAFETY: pasangan CoInitializeEx yang berhasil, di thread yang sama.
        unsafe { CoUninitialize() };
        result
    };
    std::thread::spawn(run)
        .join()
        .map_err(|_| io::Error::other("thread berhenti"))?
        .map_err(io::Error::other)
}

#[cfg(target_os = "macos")]
pub(crate) fn launch(target: &OsStr) -> io::Result<()> {
    let status = std::process::Command::new("/usr/bin/open")
        .arg(target)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(status.to_string()))
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn launch(target: &OsStr) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        format!("belum didukung di OS ini. Alamatnya {}", target.display()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selain_https_ditolak() {
        for url in [
            "http://contoh.test",
            "file:///C:/Windows/System32/calc.exe",
            r"C:\Windows\System32\calc.exe",
            "https://contoh.test/\" --x",
            "",
        ] {
            assert_eq!(
                open(url).unwrap_err().kind(),
                io::ErrorKind::InvalidInput,
                "{url}"
            );
        }
    }
}
