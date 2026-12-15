//! "Buka dengan": program yang direkomendasikan OS untuk sebuah jenis file, seperti menu Open with di Explorer.
//!
//! Program yang menjalankan isi file (PowerShell, wscript, python, dan sejenisnya) tidak pernah masuk daftar, karena file
//! yang dibuka datang dari server. Program dipilih lewat id dari daftar ini, jadi pemanggil tidak bisa menyebut program
//! sembarangan.

use std::io;
use std::path::Path;

use crate::associated::is_script_host;
use crate::file_icon::is_valid_extension;

/// Satu program di daftar "Buka dengan".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// Path program, atau id aplikasi dari Microsoft Store.
    pub id: String,
    /// Nama yang ditampilkan.
    pub label: String,
}

/// Kalau OS tidak merekomendasikan apa pun, misalnya untuk `.bash_history` atau file tanpa ekstensi, yang dipakai daftar
/// untuk file teks. Isi file seperti itu di server hampir selalu teks.
const FALLBACK: &str = "txt";

/// Jenis yang daftarnya dipakai untuk `key`.
fn source(key: &str) -> io::Result<String> {
    check(key)?;
    if !key.is_empty() && !run(|| windows_impl::list(key))?.is_empty() {
        return Ok(key.to_owned());
    }
    Ok(FALLBACK.to_owned())
}

/// Program untuk file berjenis `key` (lihat [`crate::associated::type_key`]), sesuai urutan OS. Kedua: `true` kalau ini
/// daftar untuk file teks, karena OS tidak merekomendasikan apa pun untuk jenis itu.
pub fn list(key: &str) -> io::Result<(Vec<Program>, bool)> {
    let extension = source(key)?;
    let programs = run(|| windows_impl::list(&extension))?;
    Ok((programs, extension != key))
}

/// PNG ikon program `id` dari daftar `key`. `None` kalau tidak ada.
pub fn icon(key: &str, id: &str, size: u32) -> io::Result<Option<Vec<u8>>> {
    let extension = source(key)?;
    let extension = extension.as_str();
    if let Some(found) = run(|| windows_impl::icon(extension, id, size))? {
        return Ok(Some(found));
    }
    // Aplikasi dari Microsoft Store menyebut ikonnya sebagai resource, bukan file. Ikon programnya sendiri hampir selalu
    // sama.
    let program = Path::new(id);
    if program.is_absolute()
        && program.is_file()
        && run(|| windows_impl::list(extension))?
            .iter()
            .any(|known| known.id == id)
    {
        return crate::file_icon::program_png(program, size);
    }
    Ok(None)
}

/// Membuka `file` dengan program `id`, yang harus ada di daftar untuk jenis file itu.
pub fn open(file: &Path, id: &str) -> io::Result<()> {
    let name = file.file_name().and_then(|name| name.to_str());
    let key = name.and_then(crate::associated::type_key);
    let key = key.ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    if !file.is_absolute() {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    let extension = source(&key)?;
    run(|| windows_impl::open(&extension, file, id))
}

/// Program yang boleh ada di daftar.
#[cfg_attr(not(windows), allow(dead_code))]
fn is_allowed(id: &str) -> bool {
    let path = Path::new(id);
    let is_open_with = path
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("OpenWith.exe"));
    !is_script_host(path) && !is_open_with
}

fn check(key: &str) -> io::Result<()> {
    if key.is_empty() || is_valid_extension(key) {
        Ok(())
    } else {
        Err(io::Error::from(io::ErrorKind::InvalidInput))
    }
}

/// Di thread sendiri, dengan apartment COM-nya sendiri.
fn run<T: Send>(work: impl FnOnce() -> io::Result<T> + Send) -> io::Result<T> {
    std::thread::scope(|scope| scope.spawn(work).join())
        .map_err(|_| io::Error::other("thread berhenti"))?
}

#[cfg(windows)]
mod windows_impl {
    use std::io;
    use std::path::Path;

    use windows::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize, IDataObject,
    };
    use windows::Win32::UI::Shell::{
        ASSOC_FILTER_RECOMMENDED, BHID_DataObject, IAssocHandler, IShellItem, SHAssocEnumHandlers,
        SHCreateItemFromParsingName, SHDefExtractIconW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
    use windows::core::{HSTRING, PWSTR};

    use super::{Program, is_allowed};
    use crate::file_icon::{encode_png, windows_impl::read};

    struct Apartment;

    impl Apartment {
        fn enter() -> io::Result<Self> {
            // SAFETY: thread ini baru dibuat dan belum memakai COM.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
                .ok()
                .map_err(io::Error::other)?;
            Ok(Self)
        }
    }

    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: pasangan CoInitializeEx yang berhasil, di thread yang sama.
            unsafe { CoUninitialize() };
        }
    }

    /// Teks dari shell, yang lalu dibebaskan.
    fn take(text: PWSTR) -> Option<String> {
        if text.is_null() {
            return None;
        }
        // SAFETY: text dialokasikan shell untuk kita, berakhir dengan nol, dan dibebaskan tepat sekali di sini.
        unsafe {
            let copied = text.to_string().ok();
            CoTaskMemFree(Some(text.0.cast()));
            copied
        }
    }

    /// Setiap program yang diizinkan, sampai `each` mengembalikan `true`.
    fn each(
        extension: &str,
        mut each: impl FnMut(&IAssocHandler, String) -> io::Result<bool>,
    ) -> io::Result<()> {
        let association = HSTRING::from(format!(".{extension}"));
        // SAFETY: string hidup selama panggilan; hasilnya object COM di apartment thread ini.
        let handlers = unsafe { SHAssocEnumHandlers(&association, ASSOC_FILTER_RECOMMENDED) }
            .map_err(io::Error::other)?;
        // Batas, kalau ada pendaftaran yang tidak wajar.
        for _ in 0..64 {
            let mut slot = [None];
            let mut fetched = 0;
            // SAFETY: slot dan fetched hidup selama panggilan.
            unsafe { handlers.Next(&mut slot, Some(&raw mut fetched)) }
                .map_err(io::Error::other)?;
            let [Some(handler)] = slot else { break };
            if fetched == 0 {
                break;
            }
            // SAFETY: handler sah; teksnya dibebaskan `take`.
            let Some(id) = take(unsafe { handler.GetName() }.unwrap_or(PWSTR::null())) else {
                continue;
            };
            if is_allowed(&id) && each(&handler, id)? {
                break;
            }
        }
        Ok(())
    }

    pub fn list(extension: &str) -> io::Result<Vec<Program>> {
        let _apartment = Apartment::enter()?;
        let mut programs: Vec<Program> = Vec::new();
        each(extension, |handler, id| {
            // SAFETY: handler sah; teksnya dibebaskan `take`.
            let label = take(unsafe { handler.GetUIName() }.unwrap_or(PWSTR::null()));
            if !programs.iter().any(|program| program.id == id) {
                let label = label
                    .filter(|label| !label.trim().is_empty())
                    .unwrap_or_else(|| id.clone());
                programs.push(Program { id, label });
            }
            Ok(false)
        })?;
        Ok(programs)
    }

    pub fn icon(extension: &str, wanted: &str, size: u32) -> io::Result<Option<Vec<u8>>> {
        let _apartment = Apartment::enter()?;
        let mut found = None;
        each(extension, |handler, id| {
            if id != wanted {
                return Ok(false);
            }
            let mut path = PWSTR::null();
            let mut index = 0;
            // SAFETY: path dan index hidup selama panggilan; path dibebaskan `take`.
            let located = unsafe { handler.GetIconLocation(&raw mut path, &raw mut index) };
            let path = take(path);
            let (Ok(()), Some(path)) = (located, path) else {
                return Ok(true);
            };
            let mut icon = HICON::default();
            let file = HSTRING::from(path);
            // SAFETY: file hidup selama panggilan; ikon yang dibuat dibebaskan di bawah. Ukuran di word rendah.
            let extracted =
                unsafe { SHDefExtractIconW(&file, index, 0, Some(&raw mut icon), None, size) };
            if extracted.is_ok() && !icon.is_invalid() {
                let pixels = read(icon);
                // SAFETY: ikon ini dibuat untuk kita dan tidak dipakai lagi.
                let _ = unsafe { DestroyIcon(icon) };
                found = pixels?.map(|(width, height, rgba)| encode_png(width, height, &rgba));
            }
            Ok(true)
        })?;
        Ok(found)
    }

    pub fn open(extension: &str, file: &Path, wanted: &str) -> io::Result<()> {
        let _apartment = Apartment::enter()?;
        // Shell tidak menerima `/` sebagai pemisah folder.
        let path = HSTRING::from(file.as_os_str().to_string_lossy().replace('/', "\\"));
        // SAFETY: path hidup selama panggilan; hasilnya object COM di apartment thread ini.
        let item: IShellItem =
            unsafe { SHCreateItemFromParsingName(&path, None) }.map_err(io::Error::other)?;
        // SAFETY: item sah, dan GUID-nya konstanta.
        let data: IDataObject =
            unsafe { item.BindToHandler(None, &BHID_DataObject) }.map_err(io::Error::other)?;
        let mut opened = None;
        each(extension, |handler, id| {
            if id != wanted {
                return Ok(false);
            }
            // SAFETY: handler dan data sah selama panggilan.
            opened = Some(unsafe { handler.Invoke(&data) }.map_err(io::Error::other));
            Ok(true)
        })?;
        opened.unwrap_or_else(|| {
            Err(io::Error::new(
                io::ErrorKind::NotFound,
                "program itu tidak lagi terdaftar untuk jenis file ini",
            ))
        })
    }
}

#[cfg(not(windows))]
mod windows_impl {
    use std::io;
    use std::path::Path;

    use super::Program;

    fn unsupported<T>() -> io::Result<T> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    pub fn list(_extension: &str) -> io::Result<Vec<Program>> {
        Ok(Vec::new())
    }

    pub fn icon(_extension: &str, _id: &str, _size: u32) -> io::Result<Option<Vec<u8>>> {
        Ok(None)
    }

    pub fn open(_extension: &str, _file: &Path, _id: &str) -> io::Result<()> {
        unsupported()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn penjalan_script_tidak_masuk_daftar() {
        for id in [
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
            r"C:\Windows\System32\wscript.exe",
            r"C:\Windows\system32\OpenWith.exe",
        ] {
            assert!(!is_allowed(id), "{id}");
        }
        assert!(is_allowed(
            r"C:\Program Files\Sublime Text\sublime_text.exe"
        ));
        assert!(is_allowed("Microsoft.Windows.Photos_8wekyb3d8bbwe!App"));
    }

    #[test]
    fn ekstensi_dan_path_diperiksa() {
        assert!(list("a b").is_err() && list(".txt").is_err());
        let relative = open(Path::new("a.txt"), "x").unwrap_err();
        assert_eq!(relative.kind(), io::ErrorKind::InvalidInput);
        assert!(open(Path::new("/a.b c"), "x").is_err());
    }

    #[cfg(windows)]
    #[test]
    fn daftar_untuk_teks_tidak_kosong_dan_tanpa_penjalan_script() {
        let (programs, text) = list("txt").unwrap();
        assert!(!programs.is_empty() && !text);
        // Tanpa rekomendasi dari OS: daftar untuk file teks.
        assert_eq!(list("").unwrap(), (programs.clone(), true));
        assert_eq!(list("termulx").unwrap(), (programs.clone(), true));
        assert!(programs.iter().all(|program| is_allowed(&program.id)));
        let (powershell, _) = list("ps1").unwrap();
        assert!(
            powershell
                .iter()
                .all(|program| !program.id.to_ascii_lowercase().contains("powershell"))
        );
        let (shell, _) = list("sh").unwrap();
        assert!(
            shell
                .iter()
                .all(|program| !program.id.to_ascii_lowercase().ends_with("git-bash.exe"))
        );
    }
}
