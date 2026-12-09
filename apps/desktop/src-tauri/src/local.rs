//! Panel file PC, di samping panel server (ADR 0014).
//!
//! Di sini webview menyebut path di PC, berbeda dengan panel server (ADR 0011). Folder data TermUL, data versi Java,
//! dan `~/.ssh` dilindungi: isinya tidak ditampilkan, tidak diunggah, tidak dibuka, dan bukan tujuan unduhan.
//! Menghapus dikonfirmasi lewat dialog native dan masuk ke Recycle Bin.

use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::UNIX_EPOCH;
use std::{env, fs, io};

use serde::{Deserialize, Serialize};
use tauri::{State, WebviewWindow};
use termul_core::AppPaths;
use termul_platform::{folder, local_files};
use termul_sftp::Protected;
use termul_sftp::paths::local_name;
use tokio::task::spawn_blocking;

use crate::edits::Edits;
use crate::prompts::NativePrompter;

const MAX_ENTRIES: usize = 50_000;

pub struct Local {
    /// Sudah dinormalkan dengan [`normalize`].
    protected: Arc<Vec<PathBuf>>,
    /// Folder yang terakhir dibuka, untuk panel berikutnya.
    last: Mutex<Option<PathBuf>>,
}

impl Local {
    pub fn new(paths: &AppPaths) -> Self {
        let mut roots = vec![
            paths.config_dir().to_owned(),
            paths.cache_dir().to_owned(),
            paths.java_config_dir().to_owned(),
        ];
        if let Some(local) = env::var_os("LOCALAPPDATA") {
            roots.push(PathBuf::from(local).join("TermUL"));
        }
        if let Some(home) = env::home_dir() {
            roots.push(home.join(".ssh"));
        }
        Self {
            protected: Arc::new(roots.iter().map(|root| normalize(root)).collect()),
            last: Mutex::default(),
        }
    }

    pub fn is_protected(&self, path: &Path) -> bool {
        is_inside(&self.protected, path)
    }

    /// Untuk [`termul_sftp::UploadPlan::read`].
    pub fn protected(&self) -> Protected {
        let roots = Arc::clone(&self.protected);
        Arc::new(move |path: &Path| is_inside(&roots, path))
    }

    /// Folder PC dari webview, untuk tujuan unduhan.
    pub fn folder(&self, path: &str) -> Result<PathBuf, String> {
        let path = absolute(path)?;
        if !path.is_dir() {
            return Err(format!("Folder {} tidak ada", path.display()));
        }
        if self.is_protected(&path) {
            return Err(protected_message(&path));
        }
        Ok(path)
    }
}

fn protected_message(path: &Path) -> String {
    format!("Dilindungi TermUL, jadi tidak dipakai: {}", path.display())
}

fn is_inside(roots: &[PathBuf], path: &Path) -> bool {
    let path = normalize(path);
    roots.iter().any(|root| path.starts_with(root))
}

/// Path absolut tanpa symlink (kalau ada), tanpa awalan `\\?\`, dan dengan huruf kecil, supaya bisa dibandingkan.
fn normalize(path: &Path) -> PathBuf {
    let text = plain(&resolve(path)).to_string_lossy().to_lowercase();
    PathBuf::from(text)
}

/// Seperti `canonicalize`, juga untuk path yang belum ada: bagian yang sudah ada di-resolve (symlink dan nama pendek
/// Windows seperti `RUNNER~1`), lalu sisanya disambung. Tanpa ini, file baru di dalam folder terlarang yang ditulis
/// lewat nama pendek atau symlink tidak dikenali sebagai bagian folder itu.
fn resolve(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let mut existing = absolute.as_path();
    let mut rest = Vec::new();
    loop {
        if let Ok(resolved) = fs::canonicalize(existing) {
            return rest
                .iter()
                .rev()
                .fold(resolved, |path, part| path.join(part));
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_owned());
                existing = parent;
            }
            _ => return absolute,
        }
    }
}

/// Tanpa awalan `\\?\` dari `canonicalize`, supaya bisa ditampilkan.
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_owned()
    }
}

fn absolute(path: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(path.trim());
    let valid = path.is_absolute() && !path.components().any(|part| part == Component::ParentDir);
    if valid {
        Ok(path)
    } else {
        Err("Path di PC tidak valid".to_owned())
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalEntry {
    name: String,
    kind: &'static str,
    link: bool,
    hidden: bool,
    size: u64,
    /// Detik sejak 1970.
    modified: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalFolder {
    path: String,
    entries: Vec<LocalEntry>,
    /// Isinya tidak ditampilkan.
    protected: bool,
    truncated: bool,
}

fn entry(path: &Path, name: String, found: &fs::Metadata) -> LocalEntry {
    let link = found.file_type().is_symlink();
    // Jenis dan ukuran tujuannya, seperti panel server.
    let target = if link { fs::metadata(path).ok() } else { None };
    let shown = target.as_ref().unwrap_or(found);
    #[cfg(windows)]
    let hidden = {
        use std::os::windows::fs::MetadataExt;
        found.file_attributes() & 0x2 != 0
    };
    #[cfg(not(windows))]
    let hidden = name.starts_with('.');
    LocalEntry {
        kind: if shown.is_dir() {
            "directory"
        } else if shown.is_file() {
            "file"
        } else {
            "other"
        },
        link,
        hidden,
        size: if shown.is_file() { shown.len() } else { 0 },
        modified: shown
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|age| age.as_secs()),
        name,
    }
}

fn list(local: &Local, path: Option<String>) -> Result<LocalFolder, String> {
    let wanted = match path {
        // Seperti panel server: `~` adalah folder home.
        Some(path) if path.trim() == "~" => env::home_dir().ok_or("Folder home tidak ditemukan")?,
        Some(path) => absolute(&path)?,
        None => {
            let last = local
                .last
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            last.or_else(env::home_dir)
                .ok_or("Folder home tidak ditemukan")?
        }
    };
    let resolved = fs::canonicalize(&wanted).map_err(|error| failed(&wanted, &error))?;
    let shown = plain(&resolved);
    if !resolved.is_dir() {
        return Err(format!("Bukan folder: {}", shown.display()));
    }
    *local.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(shown.clone());
    let mut folder = LocalFolder {
        path: shown.display().to_string(),
        entries: Vec::new(),
        protected: local.is_protected(&resolved),
        truncated: false,
    };
    if folder.protected {
        return Ok(folder);
    }
    for item in fs::read_dir(&resolved).map_err(|error| failed(&shown, &error))? {
        if folder.entries.len() >= MAX_ENTRIES {
            folder.truncated = true;
            break;
        }
        let Ok(item) = item else { continue };
        let Ok(found) = item.metadata() else { continue };
        // Nama yang bukan Unicode tidak bisa dipakai lagi lewat webview.
        let Ok(name) = item.file_name().into_string() else {
            continue;
        };
        folder.entries.push(entry(&item.path(), name, &found));
    }
    Ok(folder)
}

fn failed(path: &Path, error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => format!("Tidak ditemukan: {}", path.display()),
        io::ErrorKind::PermissionDenied => format!("Tidak punya izin untuk {}", path.display()),
        _ => format!("{} tidak bisa dibuka: {error}", path.display()),
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())?
}

/// Isi folder PC. Tanpa `path`, folder yang terakhir dibuka atau folder home.
#[tauri::command]
pub async fn local_list(
    local: State<'_, Arc<Local>>,
    path: Option<String>,
) -> Result<LocalFolder, String> {
    let local = Arc::clone(&local);
    blocking(move || list(&local, path)).await
}

#[tauri::command(async)]
pub fn local_drives() -> Vec<String> {
    local_files::drives()
        .iter()
        .map(|drive| drive.display().to_string())
        .collect()
}

/// Membuka file PC untuk diedit, dengan aturan yang sama seperti file server (ADR 0012): program bawaan Windows kalau
/// aman, editor untuk teks yang dijalankan Windows seperti `.js`, dan file biner seperti `.exe` tidak dibuka.
#[tauri::command]
pub async fn local_open(
    local: State<'_, Arc<Local>>,
    edits: State<'_, Edits>,
    path: String,
) -> Result<(), String> {
    let local = Arc::clone(&local);
    let file = blocking(move || {
        let path = absolute(&path)?;
        if local.is_protected(&path) {
            return Err(protected_message(&path));
        }
        if !path.is_file() {
            return Err(format!("Bukan file: {}", path.display()));
        }
        Ok(path)
    })
    .await?;
    edits
        .launch(&file, false, None)
        .await
        .map_err(|error| error.to_string())
}

/// Membuka folder (atau folder yang memuat file itu) di Explorer.
#[tauri::command]
pub async fn local_reveal(local: State<'_, Arc<Local>>, path: String) -> Result<(), String> {
    let local = Arc::clone(&local);
    blocking(move || {
        let path = absolute(&path)?;
        let folder_path = local_files::folder_of(&path)
            .ok_or("Folder tidak ditemukan")?
            .to_owned();
        if local.is_protected(&folder_path) {
            return Err(protected_message(&folder_path));
        }
        folder::open(&folder_path).map_err(|error| error.to_string())
    })
    .await
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LocalChange {
    MakeDirectory { directory: String, name: String },
    Rename { path: String, name: String },
}

/// Folder baru atau ganti nama. Tidak pernah menimpa.
#[tauri::command]
pub async fn local_change(local: State<'_, Arc<Local>>, change: LocalChange) -> Result<(), String> {
    let local = Arc::clone(&local);
    blocking(move || {
        let (source, directory, name) = match &change {
            LocalChange::MakeDirectory { directory, name } => (None, absolute(directory)?, name),
            LocalChange::Rename { path, name } => {
                let path = absolute(path)?;
                let parent = path.parent().ok_or("Path di PC tidak valid")?.to_owned();
                (Some(path), parent, name)
            }
        };
        let name = local_name(name.trim())
            .ok_or_else(|| format!("Nama {name} tidak bisa dipakai di Windows"))?;
        let target = directory.join(name);
        for path in source.iter().chain([&directory, &target]) {
            if local.is_protected(path) {
                return Err(protected_message(path));
            }
        }
        if fs::symlink_metadata(&target).is_ok() {
            return Err(format!("Sudah ada: {}", target.display()));
        }
        let done = match source {
            None => fs::create_dir(&target),
            Some(source) => fs::rename(&source, &target),
        };
        done.map_err(|error| failed(&target, &error))
    })
    .await
}

/// Memindahkan ke Recycle Bin setelah user menyetujuinya di dialog native. `false` kalau dibatalkan.
#[tauri::command]
pub async fn local_delete(
    window: WebviewWindow,
    local: State<'_, Arc<Local>>,
    prompter: State<'_, NativePrompter>,
    paths: Vec<String>,
) -> Result<bool, String> {
    let paths = paths
        .iter()
        .map(|path| absolute(path))
        .collect::<Result<Vec<_>, _>>()?;
    if paths.is_empty() || paths.iter().any(|path| path.parent().is_none()) {
        return Err("Path di PC tidak valid".to_owned());
    }
    if let Some(path) = paths.iter().find(|path| local.is_protected(path)) {
        return Err(protected_message(path));
    }
    let shown: Vec<_> = paths
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    if !prompter.for_window(&window).delete_local(&shown).await {
        return Ok(false);
    }
    blocking(move || {
        local_files::recycle(&paths)
            .map_err(|error| format!("Gagal dipindah ke Recycle Bin: {error}"))?;
        log::info!("{} item di PC dipindah ke Recycle Bin", paths.len());
        Ok(true)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_data_dan_ssh_dilindungi() {
        let dir = tempfile::tempdir().unwrap();
        let ssh = dir.path().join("home").join(".ssh");
        fs::create_dir_all(&ssh).unwrap();
        fs::write(ssh.join("id_ed25519"), "palsu").unwrap();
        let roots = vec![normalize(&ssh)];
        let upper = PathBuf::from(ssh.to_string_lossy().to_uppercase());

        assert!(is_inside(&roots, &ssh.join("id_ed25519")));
        assert!(is_inside(&roots, &upper));
        assert!(is_inside(&roots, &ssh.join("belum-ada")));
        assert!(!is_inside(&roots, &dir.path().join("home")));
        assert!(!is_inside(&roots, &dir.path().join("home").join(".sshx")));
    }

    #[test]
    fn folder_dilindungi_bukan_tujuan_unduhan_dan_tidak_diunggah() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("TermUL-Rust");
        fs::create_dir_all(data.join("config")).unwrap();
        let local = Local {
            protected: Arc::new(vec![normalize(&data)]),
            last: Mutex::default(),
        };
        let refused = local.folder(&data.join("config").display().to_string());
        assert!(refused.unwrap_err().starts_with("Dilindungi TermUL"));
        assert!(local.folder(&dir.path().display().to_string()).is_ok());
        assert!(local.folder("relatif").is_err());
        let protected = local.protected();
        assert!(protected(&data.join("vault.bin")) && !protected(dir.path()));
    }

    #[test]
    fn path_dari_webview_harus_absolut_tanpa_naik() {
        assert!(absolute("relatif").is_err());
        if cfg!(windows) {
            assert!(absolute(r"C:\a\..\b").is_err());
            assert!(absolute(r"C:\Users").is_ok());
        }
        assert_eq!(plain(Path::new(r"\\?\C:\a")), PathBuf::from(r"C:\a"));
        assert_eq!(
            plain(Path::new(r"\\?\UNC\srv\a")),
            PathBuf::from(r"\\srv\a")
        );
    }

    #[test]
    fn isi_folder_dibaca_dan_folder_terlindung_kosong() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.txt"), "12345").unwrap();
        fs::create_dir(dir.path().join("sub")).unwrap();
        let local = Local {
            protected: Arc::new(vec![normalize(&dir.path().join("sub"))]),
            last: Mutex::default(),
        };
        let folder = list(&local, Some(dir.path().display().to_string())).unwrap();
        let mut names: Vec<_> = folder
            .entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.kind, entry.size))
            .collect();
        names.sort();
        assert_eq!(names, [("a.txt", "file", 5), ("sub", "directory", 0)]);
        assert!(!folder.protected);

        let inside = list(&local, Some(dir.path().join("sub").display().to_string())).unwrap();
        assert!(inside.protected && inside.entries.is_empty());
        // Tanpa path: folder terakhir.
        assert_eq!(list(&local, None).unwrap().path, inside.path);
        let home = list(&local, Some("~".to_owned())).unwrap().path;
        assert_eq!(
            PathBuf::from(home),
            plain(&fs::canonicalize(env::home_dir().unwrap()).unwrap())
        );
    }
}
