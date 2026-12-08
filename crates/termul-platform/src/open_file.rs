//! Dialog "Buka file" dan "Simpan sebagai" bawaan OS.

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

/// Lokasi untuk menyimpan file, atau `None` kalau dibatalkan. Kalau file-nya sudah ada, dialog menanyakan dulu apakah boleh
/// ditimpa. `file_name` adalah nama awal, dan ekstensi dari `file_type` ditambahkan kalau user tidak menulisnya.
#[cfg(windows)]
pub fn save(
    owner: isize,
    title: &str,
    file_name: &str,
    file_type: FileType<'_>,
) -> Result<Option<PathBuf>, DialogError> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| windows_impl::save(owner, title, file_name, file_type))
            .join()
    })
    .map_err(|_| DialogError::Failed)?
    .map_err(|_| DialogError::Failed)
}

/// Satu file atau lebih. Kosong kalau dibatalkan.
#[cfg(windows)]
pub fn pick_files(owner: isize, title: &str) -> Result<Vec<PathBuf>, DialogError> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| windows_impl::pick_files(owner, title))
            .join()
    })
    .map_err(|_| DialogError::Failed)?
    .map_err(|_| DialogError::Failed)
}

#[cfg(not(windows))]
pub fn pick_files(_owner: isize, _title: &str) -> Result<Vec<PathBuf>, DialogError> {
    Err(DialogError::Unsupported)
}

/// Folder pilihan user, atau `None` kalau dibatalkan.
#[cfg(windows)]
pub fn pick_folder(owner: isize, title: &str) -> Result<Option<PathBuf>, DialogError> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| windows_impl::pick_folder(owner, title))
            .join()
    })
    .map_err(|_| DialogError::Failed)?
    .map_err(|_| DialogError::Failed)
}

#[cfg(not(windows))]
pub fn pick_folder(_owner: isize, _title: &str) -> Result<Option<PathBuf>, DialogError> {
    Err(DialogError::Unsupported)
}

#[cfg(not(windows))]
pub fn save(
    _owner: isize,
    _title: &str,
    _file_name: &str,
    _file_type: FileType<'_>,
) -> Result<Option<PathBuf>, DialogError> {
    Err(DialogError::Unsupported)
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
        FILEOPENDIALOGOPTIONS, FOS_ALLOWMULTISELECT, FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST,
        FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
        FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog, IShellItem,
        SIGDN_FILESYSPATH,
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
        // SAFETY: tanpa syarat; object COM dibuat di apartment thread ini.
        let dialog: IFileOpenDialog =
            unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)? };
        let options = FOS_FILEMUSTEXIST.0;
        let shown = show(&dialog, owner, title, Some(file_type), options, None)?;
        shown.then(|| result(&dialog)).transpose()
    }

    pub fn pick_files(owner: isize, title: &str) -> Result<Vec<PathBuf>> {
        let _apartment = Apartment::enter()?;
        // SAFETY: tanpa syarat; object COM dibuat di apartment thread ini.
        let dialog: IFileOpenDialog =
            unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)? };
        let options = FOS_FILEMUSTEXIST.0 | FOS_ALLOWMULTISELECT.0;
        if !show(&dialog, owner, title, None, options, None)? {
            return Ok(Vec::new());
        }
        // SAFETY: dialog sudah selesai dengan jawaban OK, dan indeksnya di bawah jumlah item.
        unsafe {
            let items = dialog.GetResults()?;
            (0..items.GetCount()?)
                .map(|index| path_of(&items.GetItemAt(index)?))
                .collect()
        }
    }

    pub fn pick_folder(owner: isize, title: &str) -> Result<Option<PathBuf>> {
        let _apartment = Apartment::enter()?;
        // SAFETY: tanpa syarat; object COM dibuat di apartment thread ini.
        let dialog: IFileOpenDialog =
            unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)? };
        let options = FOS_PICKFOLDERS.0 | FOS_PATHMUSTEXIST.0;
        let shown = show(&dialog, owner, title, None, options, None)?;
        shown.then(|| result(&dialog)).transpose()
    }

    pub fn save(
        owner: isize,
        title: &str,
        file_name: &str,
        file_type: FileType<'_>,
    ) -> Result<Option<PathBuf>> {
        let _apartment = Apartment::enter()?;
        // SAFETY: tanpa syarat; object COM dibuat di apartment thread ini.
        let dialog: IFileSaveDialog =
            unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)? };
        let options = FOS_OVERWRITEPROMPT.0 | FOS_PATHMUSTEXIST.0;
        let shown = show(
            &dialog,
            owner,
            title,
            Some(file_type),
            options,
            Some(file_name),
        )?;
        shown.then(|| result(&dialog)).transpose()
    }

    fn result(dialog: &IFileDialog) -> Result<PathBuf> {
        // SAFETY: hanya dipanggil setelah dialog dijawab OK; kalau belum, GetResult mengembalikan error.
        path_of(&unsafe { dialog.GetResult()? })
    }

    fn path_of(item: &IShellItem) -> Result<PathBuf> {
        // SAFETY: path dari shell disalin dulu, lalu dibebaskan tepat sekali.
        unsafe {
            let path = item.GetDisplayName(SIGDN_FILESYSPATH)?;
            let copied = OsString::from_wide(path.as_wide());
            CoTaskMemFree(Some(path.as_ptr().cast()));
            Ok(copied.into())
        }
    }

    /// Bagian yang sama untuk semua dialog. Hasilnya `false` kalau dibatalkan. `options` ditambahkan ke pilihan bawaannya.
    fn show(
        dialog: &IFileDialog,
        owner: isize,
        title: &str,
        file_type: Option<FileType<'_>>,
        options: u32,
        file_name: Option<&str>,
    ) -> Result<bool> {
        let title = HSTRING::from(title);
        let (label, pattern) = file_type.map_or(("", ""), |kind| (kind.label, kind.pattern));
        let extension = HSTRING::from(pattern.trim_start_matches("*."));
        let (label, pattern) = (HSTRING::from(label), HSTRING::from(pattern));
        let types = [COMDLG_FILTERSPEC {
            pszName: PCWSTR(label.as_ptr()),
            pszSpec: PCWSTR(pattern.as_ptr()),
        }];
        let owner = HWND(owner as *mut c_void);
        // SAFETY: semua string hidup sampai fungsi ini selesai.
        unsafe {
            let current = dialog.GetOptions()?;
            let wanted = current | FOS_FORCEFILESYSTEM | FOS_DONTADDTORECENT;
            dialog.SetOptions(wanted | FILEOPENDIALOGOPTIONS(options))?;
            dialog.SetTitle(&title)?;
            // Ditolak dialog yang memilih folder.
            if file_type.is_some() {
                dialog.SetFileTypes(&types)?;
            }
            if let Some(name) = file_name {
                dialog.SetFileName(&HSTRING::from(name))?;
                dialog.SetDefaultExtension(&extension)?;
            }
            match dialog.Show((!owner.is_invalid()).then_some(owner)) {
                Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => Ok(false),
                shown => shown.map(|()| true),
            }
        }
    }
}
