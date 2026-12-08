//! Membuka salinan file dari server, dengan editor atau dengan aplikasi bawaan OS. Isinya tidak tepercaya.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Jenis file yang boleh dibuka aplikasi bawaan OS. Sengaja daftar yang diizinkan: OS menjalankan banyak jenis file yang
/// tidak terlihat seperti program. HTML dan SVG tidak termasuk karena bisa memuat script.
const VIEWABLE: [&str; 36] = [
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "tif", "tiff", "heic",
    "avif", // gambar
    "pdf", "docx", "xlsx", "pptx", "odt", "ods", "odp", // dokumen tanpa macro
    "mp3", "wav", "ogg", "flac", "m4a", "mp4", "mkv", "webm", "mov", "avi", // media
    "zip", "7z", "rar", "tar", "gz", "tgz", "bz2", "xz", // arsip
];

/// Aplikasi bawaan OS boleh membuka file ini. Yang lain dibuka dengan editor, yang hanya membacanya.
pub fn is_viewable(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| VIEWABLE.contains(&extension.to_ascii_lowercase().as_str()))
}

/// Membuka dengan aplikasi bawaan OS. Gagal kalau jenisnya tidak diizinkan, atau belum ada aplikasinya.
pub fn view(path: &Path) -> io::Result<()> {
    if !path.is_absolute() || !is_viewable(path) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "jenis file ini tidak dibuka dengan aplikasi bawaan",
        ));
    }
    crate::browser::launch(path.as_os_str())
}

/// Menandai salinan sebagai file dari internet, supaya Office membukanya di Protected View dan Windows memperingatkan
/// sebelum menjalankan isi arsip. Disk yang tidak mendukungnya diabaikan.
pub fn mark_untrusted(path: &Path) {
    #[cfg(windows)]
    {
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        let _ = std::fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
    #[cfg(not(windows))]
    let _ = path;
}

/// Editor yang terpasang, kalau user belum memilih sendiri. Selalu ada di Windows, karena pilihan terakhirnya Notepad.
pub fn find_editor() -> Option<PathBuf> {
    candidates(|name| std::env::var_os(name).map(PathBuf::from))
        .into_iter()
        .find(|path| is_editor(path))
}

#[cfg(windows)]
fn candidates(folder: impl Fn(&str) -> Option<PathBuf>) -> Vec<PathBuf> {
    [
        ("LOCALAPPDATA", r"Programs\Microsoft VS Code\Code.exe"),
        ("ProgramFiles", r"Microsoft VS Code\Code.exe"),
        ("ProgramFiles", r"Notepad++\notepad++.exe"),
        ("ProgramFiles(x86)", r"Notepad++\notepad++.exe"),
        ("ProgramFiles", r"Sublime Text\sublime_text.exe"),
        ("SystemRoot", r"System32\notepad.exe"),
    ]
    .into_iter()
    .filter_map(|(variable, program)| Some(folder(variable)?.join(program)))
    .collect()
}

#[cfg(not(windows))]
fn candidates(_folder: impl Fn(&str) -> Option<PathBuf>) -> Vec<PathBuf> {
    Vec::new()
}

/// File batch tidak diterima: argumennya dibaca `cmd.exe` dengan aturan lain.
pub fn is_editor(path: &Path) -> bool {
    let is_program = !cfg!(windows)
        || path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
    path.is_absolute() && is_program && path.is_file()
}

/// Menjalankan editor dengan `file` sebagai satu-satunya argumen. Tidak menunggu editornya ditutup.
pub fn edit(editor: &Path, file: &Path) -> io::Result<()> {
    // Path absolut tidak bisa terbaca sebagai opsi.
    if !file.is_absolute() {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    run_editor(editor, &[file.as_os_str().to_owned()])
}

/// Menjalankan editor dengan argumen yang disetujui user. Tanpa shell: setiap argumen diteruskan apa adanya.
pub fn run_editor(editor: &Path, arguments: &[OsString]) -> io::Result<()> {
    if !is_editor(editor) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("editor {} tidak ditemukan", editor.display()),
        ));
    }
    let inherited = std::env::vars_os().map(|(name, _)| name);
    let mut child = editor_command(editor, arguments, inherited)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Di Unix, proses yang selesai harus ditunggu supaya tidak tertinggal sebagai zombie.
    if cfg!(unix) {
        std::thread::spawn(move || child.wait());
    }
    Ok(())
}

/// Tanpa variabel yang mengubah editor menjadi penjalan script, juga kalau masih ada di proses ini.
fn editor_command(
    editor: &Path,
    arguments: &[OsString],
    inherited: impl Iterator<Item = OsString>,
) -> Command {
    let mut command = Command::new(editor);
    for name in inherited {
        if name.to_str().is_none_or(crate::environment::is_risky) {
            command.env_remove(name);
        }
    }
    command.args(arguments);
    command
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    #[test]
    fn hanya_jenis_yang_dikenal_dibuka_aplikasi_bawaan() {
        for name in ["a.png", "a.PDF", "a.tar.gz", "laporan akhir.xlsx"] {
            assert!(is_viewable(Path::new(name)), "{name}");
        }
        for name in [
            "a.exe",
            "a.bat",
            "a.lnk",
            "a.png.exe",
            "a.docm",
            "a.html",
            "a.svg",
            "a.js",
            "a.iso",
            "a.rdp",
            "a",
            ".pdf",
            "a.pdf ",
        ] {
            assert!(!is_viewable(Path::new(name)), "{name}");
        }
        let program = std::env::temp_dir().join("a.exe");
        assert_eq!(
            view(&program).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert!(view(Path::new("a.png")).is_err());
    }

    /// Dengan `ELECTRON_RUN_AS_NODE`, VS Code menjalankan isi file sebagai JavaScript.
    #[test]
    fn editor_tidak_mewarisi_variabel_yang_menjalankan_file() {
        let inherited = ["ELECTRON_RUN_AS_NODE", "NODE_OPTIONS", "PATH"].map(OsString::from);
        let command = editor_command(
            Path::new("/editor"),
            &[OsString::from("/a.txt")],
            inherited.into_iter(),
        );
        let changed: Vec<_> = command.get_envs().collect();
        assert_eq!(
            changed,
            [
                (OsStr::new("ELECTRON_RUN_AS_NODE"), None),
                (OsStr::new("NODE_OPTIONS"), None)
            ]
        );
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            [OsStr::new("/a.txt")]
        );
    }

    #[test]
    fn hanya_program_yang_bisa_menjadi_editor() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["editor.exe", "editor.cmd"] {
            std::fs::write(dir.path().join(name), "").unwrap();
        }
        assert!(is_editor(&dir.path().join("editor.exe")));
        assert!(!is_editor(&dir.path().join("hilang.exe")));
        assert!(!is_editor(Path::new("editor.exe")) && !is_editor(dir.path()));
        if cfg!(windows) {
            assert!(!is_editor(&dir.path().join("editor.cmd")));
            assert!(find_editor().is_some());
        }
        let missing = edit(&dir.path().join("hilang.exe"), &dir.path().join("a"));
        assert_eq!(missing.unwrap_err().kind(), io::ErrorKind::NotFound);
    }
}
