//! Lokasi file wallpaper desktop yang sedang dipakai, untuk gambar latar terminal. Sama dengan versi Java.

use std::path::{Path, PathBuf};

/// `None` kalau wallpaper-nya tidak ditemukan, misalnya warna polos, atau di OS yang belum didukung.
#[cfg(windows)]
pub fn current() -> Option<PathBuf> {
    let transcoded = std::env::var_os("APPDATA").map(|app_data| {
        Path::new(&app_data)
            .join("Microsoft")
            .join("Windows")
            .join("Themes")
            .join("TranscodedWallpaper")
    });
    resolve(windows_impl::api_path(), transcoded.as_deref())
}

#[cfg(not(windows))]
pub fn current() -> Option<PathBuf> {
    None
}

/// Path dari Windows dipakai kalau file-nya ada. Kalau tidak, misalnya saat wallpaper berganti otomatis, dipakai salinan
/// wallpaper aktif yang disimpan Windows di `transcoded`.
#[cfg_attr(not(windows), allow(dead_code))]
fn resolve(api: Option<PathBuf>, transcoded: Option<&Path>) -> Option<PathBuf> {
    api.filter(|path| path.is_file())
        .or_else(|| transcoded.filter(|path| path.is_file()).map(Path::to_owned))
}

#[cfg(windows)]
mod windows_impl {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;

    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };

    /// Sama dengan batas di versi Java.
    const MAX_PATH_CHARS: usize = 520;

    pub fn api_path() -> Option<PathBuf> {
        let mut buffer = [0u16; MAX_PATH_CHARS];
        // SAFETY: buffer hidup selama panggilan, dan panjangnya dalam karakter diberikan lewat uiparam.
        unsafe {
            SystemParametersInfoW(
                SPI_GETDESKWALLPAPER,
                MAX_PATH_CHARS as u32,
                Some(buffer.as_mut_ptr().cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .ok()?;
        let end = buffer
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(buffer.len());
        (end > 0).then(|| OsString::from_wide(&buffer[..end]).into())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn path_dari_windows_dipakai_kalau_file_nya_ada() {
        let dir = tempfile::tempdir().unwrap();
        let api = dir.path().join("wall.jpg");
        let transcoded = dir.path().join("TranscodedWallpaper");
        fs::write(&api, "x").unwrap();
        fs::write(&transcoded, "x").unwrap();

        assert_eq!(resolve(Some(api.clone()), Some(&transcoded)), Some(api));
    }

    #[test]
    fn salinan_windows_dipakai_kalau_path_kosong_atau_hilang() {
        let dir = tempfile::tempdir().unwrap();
        let transcoded = dir.path().join("TranscodedWallpaper");
        fs::write(&transcoded, "x").unwrap();

        assert_eq!(resolve(None, Some(&transcoded)), Some(transcoded.clone()));
        let missing = dir.path().join("hilang.jpg");
        assert_eq!(resolve(Some(missing), Some(&transcoded)), Some(transcoded));
    }

    #[test]
    fn kosong_kalau_tidak_ada_yang_ada() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            resolve(
                Some(dir.path().join("hilang.jpg")),
                Some(&dir.path().join("juga"))
            ),
            None
        );
        assert_eq!(
            resolve(Some(dir.path().to_owned()), None),
            None,
            "folder bukan file"
        );
        assert_eq!(resolve(None, None), None);
    }
}
