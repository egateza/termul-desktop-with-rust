//! Membuka folder di pengelola file bawaan OS.

use std::io;
use std::path::Path;

pub fn open(path: &Path) -> io::Result<()> {
    // Explorer membuka folder Documents kalau folder yang diminta tidak ada.
    if !path.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} tidak ada", path.display()),
        ));
    }
    launch(path)
}

#[cfg(windows)]
fn launch(path: &Path) -> io::Result<()> {
    use std::ffi::OsString;
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::Command;

    // Path lengkap, supaya explorer.exe lain di PATH atau folder kerja tidak ikut terpakai.
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| OsString::from(r"C:\Windows"));
    // Selalu dikutip: explorer memisahkan argumen di koma. Nama folder di Windows tidak bisa memuat tanda kutip.
    let mut argument = OsString::from("\"");
    argument.push(path);
    argument.push("\"");
    Command::new(PathBuf::from(windows).join("explorer.exe"))
        .raw_arg(argument)
        .spawn()
        .map(drop)
}

#[cfg(not(windows))]
fn launch(path: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        format!("belum didukung di OS ini. Lokasinya {}", path.display()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_yang_tidak_ada_ditolak() {
        let path = std::env::temp_dir().join("termul-folder-yang-tidak-ada");
        assert_eq!(open(&path).unwrap_err().kind(), io::ErrorKind::NotFound);
    }
}
