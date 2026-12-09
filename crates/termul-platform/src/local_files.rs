//! Panel file PC: daftar drive dan hapus ke Recycle Bin.

use std::io;
use std::path::{Path, PathBuf};

/// Drive yang ada, misalnya `C:\`. Di OS lain hanya `/`.
pub fn drives() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        // SAFETY: tanpa syarat.
        let mask = unsafe { windows::Win32::Storage::FileSystem::GetLogicalDrives() };
        (0..26u8)
            .filter(|index| mask & (1 << index) != 0)
            .map(|index| PathBuf::from(format!("{}:\\", char::from(b'A' + index))))
            .collect()
    }
    #[cfg(not(windows))]
    {
        vec![PathBuf::from("/")]
    }
}

/// Memindahkan file dan folder ke Recycle Bin, tanpa dialog Windows: pemanggil sudah meminta persetujuan user.
pub fn recycle(paths: &[PathBuf]) -> io::Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    if paths
        .iter()
        .any(|path| !path.is_absolute() || path.parent().is_none())
    {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    recycle_paths(paths)
}

#[cfg(windows)]
fn recycle_paths(paths: &[PathBuf]) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW,
        SHFileOperationW,
    };
    use windows::core::PCWSTR;

    // Daftar path dipisah nol, diakhiri dua nol.
    let mut from: Vec<u16> = Vec::new();
    for path in paths {
        if path.as_os_str().encode_wide().any(|unit| unit == 0) {
            return Err(io::Error::from(io::ErrorKind::InvalidInput));
        }
        from.extend(path.as_os_str().encode_wide());
        from.push(0);
    }
    from.push(0);
    let flags = FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_SILENT.0 | FOF_NOERRORUI.0;
    let mut operation = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: flags as u16,
        ..SHFILEOPSTRUCTW::default()
    };
    // SAFETY: `from` hidup selama panggilan dan berakhir dengan dua nol; field lain kosong atau berisi flag.
    let code = unsafe { SHFileOperationW(&raw mut operation) };
    if code != 0 {
        return Err(io::Error::other(format!(
            "Recycle Bin menolak (kode {code})"
        )));
    }
    if operation.fAnyOperationsAborted.as_bool() {
        return Err(io::Error::from(io::ErrorKind::Interrupted));
    }
    Ok(())
}

#[cfg(not(windows))]
fn recycle_paths(_paths: &[PathBuf]) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

/// Folder yang memuat `path`, untuk Explorer.
pub fn folder_of(path: &Path) -> Option<&Path> {
    if path.is_dir() {
        Some(path)
    } else {
        path.parent()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_yang_tidak_jelas_ditolak() {
        assert!(recycle(&[]).is_ok());
        assert!(recycle(&[PathBuf::from("relatif")]).is_err());
        if cfg!(windows) {
            assert!(recycle(&[PathBuf::from("C:\\")]).is_err());
            assert!(drives().iter().any(|drive| drive == Path::new("C:\\")));
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "mengisi Recycle Bin user; jalankan sendiri dengan --ignored"]
    fn file_dipindah_ke_recycle_bin() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("hapus-saya.txt");
        std::fs::write(&file, "x").unwrap();
        recycle(std::slice::from_ref(&file)).unwrap();
        assert!(!file.exists());
    }
}
