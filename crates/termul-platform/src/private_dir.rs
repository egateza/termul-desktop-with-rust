//! Folder yang hanya bisa dibuka user ini, untuk salinan file server.

use std::io;
use std::path::Path;

/// Membuat folder beserta induknya. Di Windows, izinnya diwarisi semua isinya. Folder yang sudah ada dipakai apa adanya.
pub fn create(path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match create_one(path) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists && path.is_dir() => Ok(()),
        result => result,
    }
}

#[cfg(unix)]
fn create_one(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().mode(0o700).create(path)
}

#[cfg(not(any(unix, windows)))]
fn create_one(path: &Path) -> io::Result<()> {
    std::fs::create_dir(path)
}

#[cfg(windows)]
fn create_one(path: &Path) -> io::Result<()> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
    use windows::Win32::Storage::FileSystem::CreateDirectoryW;
    use windows::core::HSTRING;

    // P: tidak mewarisi izin folder induk. OICI: diwarisi file dan folder di dalamnya. FA: akses penuh.
    let rules = HSTRING::from(format!("D:P(A;OICI;FA;;;{})", current_user()?));
    let path = HSTRING::from(path.as_os_str());
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: rules berakhir dengan nol, dan descriptor menerima memori yang dibebaskan di bawah.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &rules,
            SDDL_REVISION_1,
            &raw mut descriptor,
            None,
        )?;
    }
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: false.into(),
    };
    // SAFETY: path, attributes, dan descriptor hidup selama panggilan.
    let created = unsafe { CreateDirectoryW(&path, Some(&raw const attributes)) };
    // SAFETY: descriptor dialokasikan Windows di atas dan tidak dipakai lagi.
    unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
    created.map_err(|error| {
        // Kode aslinya, supaya `io::ErrorKind` yang dihasilkan benar.
        io::Error::from_raw_os_error(error.code().0 & 0xffff)
    })
}

/// SID user yang menjalankan proses ini, dalam bentuk `S-1-5-...`.
#[cfg(windows)]
fn current_user() -> io::Result<String> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::core::PWSTR;

    /// Cukup untuk TOKEN_USER beserta SID terpanjang (68 byte).
    const WORDS: usize = 32;

    let mut token = HANDLE::default();
    // SAFETY: token menerima handle yang ditutup di bawah.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token)? };
    // u64, supaya alignment-nya cukup untuk pointer di TOKEN_USER.
    let mut buffer = [0u64; WORDS];
    let mut length = 0;
    // SAFETY: ukuran buffer diberikan apa adanya, dan buffer hidup selama panggilan.
    let read = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            size_of_val(&buffer) as u32,
            &raw mut length,
        )
    };
    // SAFETY: handle dibuka di atas dan tidak dipakai lagi.
    let _ = unsafe { CloseHandle(token) };
    read?;
    let mut text = PWSTR::null();
    // SAFETY: GetTokenInformation berhasil, jadi buffer berisi TOKEN_USER yang SID-nya juga ada di buffer itu. Teksnya
    // disalin sebelum dibebaskan.
    unsafe {
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        ConvertSidToStringSidW(user.User.Sid, &raw mut text)?;
        let sid = text.to_string();
        LocalFree(Some(HLOCAL(text.0.cast())));
        sid.map_err(io::Error::other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_bisa_dipakai_dan_boleh_sudah_ada() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache").join("edit");
        create(&path).unwrap();
        create(&path).unwrap();
        std::fs::write(path.join("a"), "isi").unwrap();
        assert_eq!(std::fs::read(path.join("a")).unwrap(), b"isi");

        std::fs::write(dir.path().join("file"), "").unwrap();
        assert!(create(&dir.path().join("file")).is_err());
    }

    /// Termasuk file di dalamnya: hanya satu aturan, untuk user ini.
    #[cfg(windows)]
    #[test]
    fn hanya_user_ini_yang_punya_akses() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("privat");
        create(&path).unwrap();
        std::fs::write(path.join("a"), "isi").unwrap();
        for target in [path.clone(), path.join("a")] {
            let output = std::process::Command::new("icacls")
                .arg(&target)
                .output()
                .unwrap();
            let text = String::from_utf8_lossy(&output.stdout).into_owned();
            assert_eq!(text.matches(":(").count(), 1, "{text}");
            assert!(text.contains("(F)"), "{text}");
        }
    }
}
