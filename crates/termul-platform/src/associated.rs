//! Membuka file dengan program yang dikaitkan OS dengan jenis file itu, seperti klik dua kali di Explorer.
//!
//! Isi file datang dari server, jadi jenis yang *dijalankan* OS tidak pernah dibuka lewat jalan ini: ekstensinya ditolak,
//! dan program yang dikaitkan juga diperiksa, karena `.js` atau `.txt` bisa saja dikaitkan dengan penjalan script.

use std::io;
use std::path::{Path, PathBuf};

/// Ekstensi yang dijalankan OS, bukan dibuka untuk dibaca. Sama dengan daftar di versi Java, ditambah `PATHEXT`.
const RUNNABLE: &[&str] = &[
    "exe",
    "com",
    "bat",
    "cmd",
    "scr",
    "pif",
    "cpl",
    "msc",
    "msi",
    "msp",
    "mst",
    "appx",
    "appxbundle",
    "msix",
    "msixbundle",
    "appinstaller",
    "application",
    "appref-ms",
    "gadget",
    "diagcab",
    "msh",
    "msh1",
    "msh2",
    "mshxml",
    "msh1xml",
    "msh2xml",
    "ps1",
    "ps1xml",
    "ps2",
    "ps2xml",
    "psc1",
    "psc2",
    "psd1",
    "psm1",
    "vb",
    "vbe",
    "vbs",
    "js",
    "jse",
    "ws",
    "wsc",
    "wsf",
    "wsh",
    "hta",
    "jar",
    "reg",
    "inf",
    "scf",
    "lnk",
    "url",
    "website",
    "settingcontent-ms",
    "library-ms",
    "search-ms",
    "searchconnector-ms",
    "chm",
    "hlp",
    "py",
    "pyw",
    "pyc",
    "pyz",
    "rb",
    "pl",
    "iso",
    "img",
    "vhd",
    "vhdx",
    "xll",
    "xbap",
    "app",
    "command",
    "tool",
    "sh",
    "bash",
    "zsh",
    "csh",
    "ksh",
    "tcsh",
    "fish",
    "pkg",
    "mpkg",
    "dmg",
    "terminal",
    "scpt",
    "scptd",
    "applescript",
    "workflow",
    "action",
    "prefpane",
    "kext",
    "plugin",
    "bundle",
    "dylib",
    "webloc",
    "inetloc",
    "fileloc",
    "jnlp",
    "ics",
    "rdp",
    "theme",
    "deskthemepack",
    "cer",
    "crt",
    "der",
    "p7b",
    "sys",
    "drv",
    "dll",
    "ocx",
];

/// Program yang menjalankan isi file yang diberikan kepadanya.
const SCRIPT_HOSTS: &[&str] = &[
    "wscript.exe",
    "cscript.exe",
    "mshta.exe",
    "powershell.exe",
    "powershell_ise.exe",
    "pwsh.exe",
    "cmd.exe",
    "conhost.exe",
    "wt.exe",
    "python.exe",
    "pythonw.exe",
    "py.exe",
    "pyw.exe",
    "node.exe",
    "java.exe",
    "javaw.exe",
    "javaws.exe",
    "msiexec.exe",
    "rundll32.exe",
    "regsvr32.exe",
    "regedit.exe",
    "reg.exe",
    "wsl.exe",
    "wslhost.exe",
    "bash.exe",
    "sh.exe",
    "hh.exe",
    "control.exe",
    "mmc.exe",
    "msdt.exe",
    "installutil.exe",
    "msbuild.exe",
    "cmstp.exe",
    "ruby.exe",
    "rubyw.exe",
    "perl.exe",
    "php.exe",
    "php-cgi.exe",
    "autoit3.exe",
    "autohotkey.exe",
    "autohotkey64.exe",
    "certutil.exe",
    "bitsadmin.exe",
    "schtasks.exe",
    "runonce.exe",
    "git-bash.exe",
    "git-cmd.exe",
    "mintty.exe",
];

/// Program yang akan membuka sebuah file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Handler {
    Program(PathBuf),
    /// Aplikasi dari Microsoft Store, yang tidak punya path program.
    App,
    /// Belum ada yang dikaitkan: OS menanyakannya ke user.
    Ask,
    /// OS akan menjalankan file ini, atau programnya menjalankan isi file.
    Unsafe,
}

/// Ekstensi huruf kecil tanpa titik. Titik dan spasi di akhir diabaikan, seperti di Windows.
/// Seperti Windows, nama yang diawali titik seperti `.env` berekstensi `env`.
fn extension(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?.trim_end_matches(['.', ' ']);
    let (_, extension) = name.rsplit_once('.')?;
    (!extension.is_empty()).then(|| extension.to_ascii_lowercase())
}

/// Jenis file untuk "Buka dengan", ikon, dan pilihan program: ekstensi menurut aturan Windows, atau kosong untuk file
/// tanpa ekstensi. `None` kalau ekstensinya tidak wajar.
pub fn type_key(name: &str) -> Option<String> {
    match extension(Path::new(name)) {
        None if !name.trim_end_matches(['.', ' ']).contains('.') => Some(String::new()),
        None => None,
        Some(extension) => crate::file_icon::is_valid_extension(&extension).then_some(extension),
    }
}

/// OS menjalankan file ini. File tanpa ekstensi juga, karena tidak jelas apa yang akan dilakukan OS.
pub fn is_runnable(path: &Path) -> bool {
    let Some(extension) = extension(path) else {
        return true;
    };
    let in_path_ext = std::env::var("PATHEXT").is_ok_and(|list| {
        list.split(';').any(|item| {
            item.trim()
                .trim_start_matches('.')
                .eq_ignore_ascii_case(&extension)
        })
    });
    RUNNABLE.contains(&extension.as_str()) || in_path_ext
}

/// Nama file program dari path Windows (`\`) maupun Unix (`/`), di OS mana pun. `Path::file_name` hanya mengenal pemisah
/// OS yang berjalan, jadi pemeriksaan program di bawah ini tidak boleh bergantung padanya.
pub(crate) fn program_name(program: &Path) -> Option<&str> {
    program
        .to_str()?
        .rsplit(['\\', '/'])
        .next()
        .filter(|name| !name.is_empty())
}

/// Program "OpenWith.exe" Windows, yang menanyakan program ke user.
pub(crate) fn is_open_with(program: &Path) -> bool {
    program_name(program).is_some_and(|name| name.eq_ignore_ascii_case("OpenWith.exe"))
}

pub fn is_script_host(program: &Path) -> bool {
    program_name(program)
        .is_some_and(|name| SCRIPT_HOSTS.contains(&name.to_ascii_lowercase().as_str()))
}

/// Program yang dikaitkan OS dengan file ini.
pub fn handler(path: &Path) -> Handler {
    if is_runnable(path) {
        return Handler::Unsafe;
    }
    match extension(path).map(|extension| query(&extension)) {
        Some(Handler::Program(program)) if is_script_host(&program) => Handler::Unsafe,
        Some(Handler::Program(program)) if is_open_with(&program) => Handler::Ask,
        Some(handler) => handler,
        None => Handler::Unsafe,
    }
}

/// Membuka dengan program yang dikaitkan OS. `false` kalau file ini tidak boleh dibuka dengan cara itu.
pub fn open(path: &Path) -> io::Result<bool> {
    if !path.is_absolute() {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    if handler(path) == Handler::Unsafe {
        return Ok(false);
    }
    crate::browser::launch(path.as_os_str()).map(|()| true)
}

#[cfg(windows)]
fn query(extension: &str) -> Handler {
    use windows::Win32::UI::Shell::{
        ASSOCF_INIT_IGNOREUNKNOWN, ASSOCF_NOTRUNCATE, ASSOCF_VERIFY, ASSOCSTR, ASSOCSTR_APPID,
        ASSOCSTR_EXECUTABLE, AssocQueryStringW,
    };
    use windows::core::{HSTRING, PWSTR, w};

    let association = HSTRING::from(format!(".{extension}"));
    let read = |kind: ASSOCSTR| {
        let mut buffer = vec![0u16; 2048];
        let mut length = buffer.len() as u32;
        let flags = ASSOCF_INIT_IGNOREUNKNOWN | ASSOCF_NOTRUNCATE | ASSOCF_VERIFY;
        // SAFETY: buffer hidup selama panggilan, dan panjangnya diberikan dalam satuan karakter.
        let result = unsafe {
            AssocQueryStringW(
                flags,
                kind,
                &association,
                w!("open"),
                Some(PWSTR(buffer.as_mut_ptr())),
                &raw mut length,
            )
        };
        result.ok().ok()?;
        let end = buffer
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(buffer.len());
        let text = String::from_utf16(&buffer[..end]).ok()?;
        (!text.is_empty()).then_some(text)
    };
    if let Some(program) = read(ASSOCSTR_EXECUTABLE) {
        return Handler::Program(PathBuf::from(program));
    }
    match read(ASSOCSTR_APPID) {
        Some(app) if !app.eq_ignore_ascii_case("Unknown") => Handler::App,
        _ => Handler::Ask,
    }
}

/// Belum didukung: pemanggil memakai editor.
#[cfg(not(windows))]
fn query(_extension: &str) -> Handler {
    Handler::Unsafe
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jenis_yang_dijalankan_os_ditolak() {
        for name in [
            "a.exe", "a.BAT", "a.js", "a.ps1", "a.hta", "a.lnk", "a.sh", "a.py", "a.exe. ",
            "Makefile", ".lnk", "a.", "a.reg",
        ] {
            assert!(is_runnable(Path::new(name)), "{name}");
            assert_eq!(handler(Path::new(name)), Handler::Unsafe, "{name}");
        }
        for name in [
            "a.txt",
            "nginx.conf",
            "a.php",
            "a.png",
            "a.tar.gz",
            "a.env",
            ".env",
            ".bash_history",
        ] {
            assert!(!is_runnable(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn jenis_file_seperti_windows() {
        for (name, key) in [
            ("a.TXT", Some("txt")),
            (".env", Some("env")),
            (".bash_history", Some("bash_history")),
            ("arsip.tar.gz", Some("gz")),
            ("Makefile", Some("")),
            ("a.b c", None),
            // Windows membuang titik di akhir.
            ("a.", Some("")),
        ] {
            assert_eq!(type_key(name).as_deref(), key, "{name}");
        }
    }

    #[test]
    fn nama_program_sama_di_semua_os() {
        assert_eq!(
            program_name(Path::new(r"C:\Windows\System32\wscript.exe")),
            Some("wscript.exe")
        );
        assert_eq!(program_name(Path::new("/usr/bin/node")), Some("node"));
        assert_eq!(
            program_name(Path::new(r"C:\Tools/bin\cscript.exe")),
            Some("cscript.exe")
        );
        assert_eq!(program_name(Path::new(r"C:\Windows\")), None);
        assert!(is_open_with(Path::new(r"C:\Windows\system32\OpenWith.exe")));
    }

    #[test]
    fn program_penjalan_script_ditolak() {
        assert!(is_script_host(Path::new(
            r"C:\Windows\System32\WScript.exe"
        )));
        assert!(is_script_host(Path::new("/usr/bin/node.exe")));
        assert!(!is_script_host(Path::new(
            r"C:\Program Files\Sublime Text\sublime_text.exe"
        )));
    }

    #[cfg(windows)]
    #[test]
    fn jenis_yang_tidak_dikenal_ditanyakan() {
        assert_eq!(handler(Path::new("a.termul-tidak-dikenal")), Handler::Ask);
        let relative = open(Path::new("a.txt")).unwrap_err();
        assert_eq!(relative.kind(), io::ErrorKind::InvalidInput);
    }
}
