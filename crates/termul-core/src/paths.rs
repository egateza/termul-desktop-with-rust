//! Lokasi data aplikasi.

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Berbeda dari folder versi Java (`TermUL`), yang tidak boleh ditulis oleh versi ini.
const APP_DIR: &str = "TermUL-Rust";
const JAVA_APP_DIR: &str = "TermUL";

/// Environment variable yang memindahkan semua data ke satu folder, untuk dev dan test.
pub const HOME_OVERRIDE: &str = "TERMUL_HOME";

#[derive(Debug, thiserror::Error)]
pub enum PathsError {
    #[error("Folder home user tidak ditemukan")]
    HomeNotFound,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Os {
    Windows,
    Mac,
    Other,
}

impl Os {
    pub(crate) const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Other
        }
    }
}

/// Folder data aplikasi. Membuat nilai ini tidak membuat foldernya di disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    config_dir: PathBuf,
    cache_dir: PathBuf,
    java_config_dir: PathBuf,
}

impl AppPaths {
    /// Lokasi sesuai konvensi OS, atau di bawah [`HOME_OVERRIDE`] kalau diisi.
    pub fn detect() -> Result<Self, PathsError> {
        Self::resolve(Os::current(), |name| env::var_os(name), env::home_dir())
    }

    /// Semua data di bawah satu folder.
    pub fn under_root(root: &Path) -> Self {
        Self {
            config_dir: root.join("config"),
            cache_dir: root.join("cache"),
            java_config_dir: root.join("java"),
        }
    }

    fn resolve(
        os: Os,
        env: impl Fn(&str) -> Option<OsString>,
        home: Option<PathBuf>,
    ) -> Result<Self, PathsError> {
        let env_path = |name: &str| {
            env(name)
                .filter(|value| !value.to_string_lossy().trim().is_empty())
                .map(PathBuf::from)
        };
        if let Some(root) = env_path(HOME_OVERRIDE) {
            return Ok(Self::under_root(&root));
        }

        let home = home
            .filter(|path| !path.as_os_str().is_empty())
            .ok_or(PathsError::HomeNotFound)?;
        let (config_base, cache_base) = match os {
            Os::Windows => (
                env_path("APPDATA").unwrap_or_else(|| home.join(".config")),
                env_path("LOCALAPPDATA").unwrap_or_else(|| home.join(".cache")),
            ),
            Os::Mac => (
                home.join("Library").join("Application Support"),
                home.join("Library").join("Caches"),
            ),
            Os::Other => (
                env_path("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config")),
                env_path("XDG_CACHE_HOME").unwrap_or_else(|| home.join(".cache")),
            ),
        };
        Ok(Self {
            java_config_dir: config_base.join(JAVA_APP_DIR),
            config_dir: config_base.join(APP_DIR),
            cache_dir: cache_base.join(APP_DIR),
        })
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    /// Data versi Java, sumber impor. **Hanya dibaca.** Dengan [`HOME_OVERRIDE`], ini folder `java` di dalamnya, supaya
    /// dev dan test tidak menyentuh data asli.
    pub fn java_config_dir(&self) -> &Path {
        &self.java_config_dir
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    pub fn profiles_file(&self) -> PathBuf {
        self.config_dir.join("profiles.json")
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.json")
    }

    pub fn bookmarks_file(&self) -> PathBuf {
        self.config_dir.join("bookmarks.json")
    }

    pub fn snippets_file(&self) -> PathBuf {
        self.config_dir.join("snippets.json")
    }

    pub fn known_hosts_file(&self) -> PathBuf {
        self.config_dir.join("known_hosts")
    }

    /// Sertifikat FTPS yang dipercaya user, sama dengan nama file versi Java.
    pub fn ftps_known_certs_file(&self) -> PathBuf {
        self.config_dir.join("ftps_known_certs")
    }

    pub fn vault_file(&self) -> PathBuf {
        self.config_dir.join("vault.bin")
    }

    /// Tema buatan user, satu file `<id>.json` per tema.
    pub fn themes_dir(&self) -> PathBuf {
        self.config_dir.join("themes")
    }

    pub fn log_dir(&self) -> PathBuf {
        self.config_dir.join("logs")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(os: Os, vars: &[(&str, &str)]) -> AppPaths {
        let env = |name: &str| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        };
        AppPaths::resolve(os, env, Some(PathBuf::from("home"))).unwrap()
    }

    #[test]
    fn windows_memakai_appdata_dan_localappdata() {
        let paths = resolve(
            Os::Windows,
            &[("APPDATA", "roaming"), ("LOCALAPPDATA", "local")],
        );

        assert_eq!(paths.config_dir(), Path::new("roaming").join("TermUL-Rust"));
        assert_eq!(paths.cache_dir(), Path::new("local").join("TermUL-Rust"));
        assert_eq!(paths.java_config_dir(), Path::new("roaming").join("TermUL"));
    }

    #[test]
    fn mac_memakai_folder_library() {
        let paths = resolve(Os::Mac, &[("APPDATA", "abaikan")]);
        let library = Path::new("home").join("Library");

        assert_eq!(
            paths.config_dir(),
            library.join("Application Support").join(APP_DIR)
        );
        assert_eq!(paths.cache_dir(), library.join("Caches").join(APP_DIR));
    }

    #[test]
    fn os_lain_mengikuti_xdg_dan_mengabaikan_nilai_kosong() {
        let paths = resolve(
            Os::Other,
            &[("XDG_CONFIG_HOME", "cfg"), ("XDG_CACHE_HOME", " ")],
        );

        assert_eq!(paths.config_dir(), Path::new("cfg").join(APP_DIR));
        assert_eq!(
            paths.cache_dir(),
            Path::new("home").join(".cache").join(APP_DIR)
        );
    }

    #[test]
    fn override_mengalahkan_lokasi_os() {
        let paths = resolve(
            Os::Windows,
            &[("APPDATA", "roaming"), (HOME_OVERRIDE, "dev")],
        );

        assert_eq!(paths, AppPaths::under_root(Path::new("dev")));
    }

    #[test]
    fn home_tidak_ada_menghasilkan_error() {
        let result = AppPaths::resolve(Os::Other, |_| None, None);

        assert!(matches!(result, Err(PathsError::HomeNotFound)));
    }
}
