//! Dialog "Buka file" bawaan OS.

use std::path::PathBuf;

use crate::dialog::DialogError;

/// Satu jenis file yang ditawarkan, misalnya `pattern` `*.json`.
#[derive(Debug, Clone, Copy)]
pub struct FileType<'a> {
    pub label: &'a str,
    pub pattern: &'a str,
}

/// `None` kalau dibatalkan. `owner` adalah HWND, atau 0 tanpa pemilik. Memblokir pemanggil, jadi jangan dari thread UI.
#[cfg(windows)]
pub fn pick(
    owner: isize,
    title: &str,
    file_type: FileType<'_>,
) -> Result<Option<PathBuf>, DialogError> {
    // Dialog ini butuh thread dengan apartment COM-nya sendiri.
    std::thread::scope(|scope| {
        scope
            .spawn(|| windows_impl::pick(owner, title, file_type))
            .join()
    })
    .map_err(|_| DialogError::Failed)?
    .map_err(|_| DialogError::Failed)
}

#[cfg(not(windows))]
pub fn pick(
    _owner: isize,
    _title: &str,
    _file_type: FileType<'_>,
) -> Result<Option<PathBuf>, DialogError> {
    Err(DialogError::Unsupported)
}

#[cfg(windows)]
mod windows_impl {
    use std::ffi::{OsString, c_void};
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;

    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog,
        IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    use windows::core::{HSTRING, PCWSTR, Result};

    use super::FileType;

    struct Apartment;

    impl Apartment {
        fn enter() -> Result<Self> {
            // SAFETY: thread ini baru dibuat dan belum memakai COM.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
            Ok(Self)
        }
    }

    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: pasangan CoInitializeEx yang berhasil, di thread yang sama.
            unsafe { CoUninitialize() };
        }
    }

    pub fn pick(owner: isize, title: &str, file_type: FileType<'_>) -> Result<Option<PathBuf>> {
        // Dibuat pertama, jadi di-drop setelah semua object COM di bawah.
        let _apartment = Apartment::enter()?;
        let (title, label) = (HSTRING::from(title), HSTRING::from(file_type.label));
        let pattern = HSTRING::from(file_type.pattern);
        let types = [COMDLG_FILTERSPEC {
            pszName: PCWSTR(label.as_ptr()),
            pszSpec: PCWSTR(pattern.as_ptr()),
        }];
        let owner = HWND(owner as *mut c_void);
        // SAFETY: semua string hidup sampai fungsi ini selesai, dan path dari dialog dibebaskan setelah disalin.
        unsafe {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let options = dialog.GetOptions()?;
            dialog.SetOptions(
                options | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_DONTADDTORECENT,
            )?;
            dialog.SetTitle(&title)?;
            dialog.SetFileTypes(&types)?;
            match dialog.Show((!owner.is_invalid()).then_some(owner)) {
                Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => return Ok(None),
                shown => shown?,
            }
            let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let copied = OsString::from_wide(path.as_wide());
            CoTaskMemFree(Some(path.as_ptr().cast()));
            Ok(Some(copied.into()))
        }
    }
}
