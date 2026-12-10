//! Preferensi aplikasi (`config.json`). Tidak boleh berisi secret.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::files::write_atomic;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Backdrop {
    #[default]
    None,
    Blur,
    Acrylic,
    Mica,
}

/// Paket ikon UI. Nilai yang tidak dikenal, misalnya dari versi yang lebih baru, kembali ke bawaan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IconPack {
    Flat,
    #[default]
    #[serde(other)]
    Line,
}

/// Gambar di belakang teks terminal. Nilai yang tidak dikenal kembali ke tanpa gambar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TerminalImage {
    /// Dari `terminal_image_path`.
    File,
    /// Wallpaper desktop yang sedang dipakai.
    Wallpaper,
    #[default]
    #[serde(other)]
    None,
}

/// Program yang membuka file dari server.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OpenWith {
    /// Editor pilihan user untuk semua file.
    Editor,
    /// Program yang dikaitkan OS dengan jenis file itu. Jenis yang dijalankan OS tetap dibuka dengan editor.
    #[default]
    #[serde(other)]
    System,
}

/// Gaya tab terminal. Selain [`TabStyle::Theme`], namanya sama dengan `tabStyle` di versi Java.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TabStyle {
    /// Kotak per tab, seperti VS Code.
    Card,
    Underlined,
    /// Garis aksen di atas tab aktif.
    Topline,
    Pill,
    /// Garis pendek membulat di bawah teks tab aktif.
    Indicator,
    /// Tab aktif diisi warna aksen.
    Solid,
    /// Tab aktif menyatu dengan terminal di bawahnya, seperti browser.
    Browser,
    /// Tab berbentuk panah yang bersambung.
    Powerline,
    /// Gaya dari tema yang dipakai. Juga untuk nilai yang tidak dikenal.
    #[default]
    #[serde(other)]
    Theme,
}

/// Sudut tombol snippet di atas terminal. Sama dengan `snippetCorner` di versi Java.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SnippetCorner {
    TopLeft,
    BottomLeft,
    BottomRight,
    /// Juga untuk nilai yang tidak dikenal.
    #[default]
    #[serde(other)]
    TopRight,
}

/// Tampilan terminal dan window. Nilai di luar batas dirapikan [`Settings::normalized`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Font terminal yang terpasang di OS. Kosong = font bawaan.
    pub font: String,
    pub font_size: u32,
    /// Font window di luar terminal. Kosong = mengikuti tema.
    pub ui_font: String,
    /// `None` = mengikuti tema.
    pub ui_font_size: Option<u32>,
    /// Baris yang disimpan di atas layar, per tab.
    pub scrollback: u32,
    pub backdrop: Backdrop,
    /// Persen.
    pub opacity: u32,
    /// Tag bahasa UI seperti `id` atau `en`. Daftar bahasanya ada di UI, yang memakai bahasa acuan untuk tag lain.
    pub language: String,
    pub icons: IconPack,
    /// Grup di panel host yang ditutup user, misalnya `group:Produksi/Data`. Sama dengan `collapsedHostGroups` di versi
    /// Java.
    #[serde(deserialize_with = "only_strings")]
    pub collapsed_groups: Vec<String>,
    /// Host dan terminal lokal yang dinonaktifkan user: tidak tampil di panel host, tetapi tetap ada di Kelola host.
    /// Isinya id profil host, atau `shell:<key>` untuk terminal lokal.
    #[serde(deserialize_with = "only_strings")]
    pub disabled_hosts: Vec<String>,
    /// Shortcut yang diganti user: nama aksi ke kombinasi seperti `Ctrl+Shift+P`. Kosong = dimatikan. Aksi yang tidak
    /// ada di sini memakai bawaan, yang daftarnya ada di UI.
    #[serde(deserialize_with = "string_map")]
    pub shortcuts: BTreeMap<String, String>,
    /// Aksi yang shortcut-nya dinonaktifkan. Kombinasinya tetap tersimpan di [`Settings::shortcuts`] atau bawaan, jadi
    /// kembali seperti semula saat diaktifkan lagi.
    #[serde(deserialize_with = "only_strings")]
    pub disabled_shortcuts: Vec<String>,
    pub terminal_image: TerminalImage,
    /// Path file gambar untuk [`TerminalImage::File`]. Hanya path-nya yang disimpan.
    pub terminal_image_path: String,
    /// Seberapa jelas gambar terlihat di atas warna latar terminal, persen. Bawaannya sama dengan versi Java.
    pub terminal_image_visibility: u32,
    /// Persen; 0 = tajam.
    pub terminal_image_blur: u32,
    /// Memeriksa rilis baru di GitHub di latar belakang. Tidak ada yang dipasang sendiri.
    pub auto_update_check: bool,
    /// Lebar panel file di samping terminal, dalam piksel.
    pub file_panel_width: u32,
    pub open_with: OpenWith,
    /// Kolom panel file selain nama, misalnya `size` atau `owner`. Daftarnya ada di [`FILE_COLUMNS`].
    #[serde(deserialize_with = "only_strings")]
    pub file_columns: Vec<String>,
    /// Panel PC di samping panel server.
    pub file_local_panel: bool,
    /// Panel host di kiri dilipat.
    pub sidebar_hidden: bool,
    pub tab_style: TabStyle,
    /// Tombol snippet mengambang di atas terminal.
    pub snippet_button: bool,
    /// Sudutnya, dipindah dengan menyeret tombol. Berlaku untuk semua tab.
    pub snippet_corner: SnippetCorner,
    /// Bunyi sistem saat server mengirim bell (BEL), misalnya Tab tanpa hasil di shell. Sama dengan versi Java.
    pub bell_sound: bool,
    /// Window bergetar sebentar saat server mengirim bell.
    pub bell_shake: bool,
}

/// Kolom panel file yang dikenal, sesuai urutan tampilnya. Sama dengan daftar di UI.
pub const FILE_COLUMNS: [&str; 5] = ["size", "modified", "mode", "owner", "group"];

impl Default for Settings {
    fn default() -> Self {
        Self {
            font: String::new(),
            font_size: 14,
            ui_font: String::new(),
            ui_font_size: None,
            scrollback: 10_000,
            backdrop: Backdrop::None,
            opacity: 70,
            language: "id".to_owned(),
            icons: IconPack::Line,
            collapsed_groups: Vec::new(),
            disabled_hosts: Vec::new(),
            shortcuts: BTreeMap::new(),
            disabled_shortcuts: Vec::new(),
            terminal_image: TerminalImage::None,
            terminal_image_path: String::new(),
            terminal_image_visibility: 40,
            terminal_image_blur: 0,
            auto_update_check: true,
            file_panel_width: 420,
            open_with: OpenWith::System,
            file_columns: ["size", "modified", "mode"].map(str::to_owned).into(),
            file_local_panel: false,
            sidebar_hidden: false,
            tab_style: TabStyle::Theme,
            snippet_button: true,
            snippet_corner: SnippetCorner::TopRight,
            bell_sound: true,
            bell_shake: true,
        }
    }
}

impl Settings {
    #[must_use]
    pub fn normalized(self) -> Self {
        Self {
            font: font_name(&self.font),
            font_size: self.font_size.clamp(8, 32),
            ui_font: font_name(&self.ui_font),
            ui_font_size: self.ui_font_size.map(|size| size.clamp(11, 18)),
            scrollback: self.scrollback.clamp(100, 100_000),
            backdrop: self.backdrop,
            opacity: self.opacity.min(100),
            language: self
                .language
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                .take(16)
                .collect(),
            icons: self.icons,
            collapsed_groups: fold_keys(self.collapsed_groups),
            disabled_hosts: fold_keys(self.disabled_hosts),
            shortcuts: shortcuts(self.shortcuts),
            disabled_shortcuts: disabled_shortcuts(self.disabled_shortcuts),
            terminal_image: self.terminal_image,
            terminal_image_path: image_path(&self.terminal_image_path),
            terminal_image_visibility: self.terminal_image_visibility.min(100),
            terminal_image_blur: self.terminal_image_blur.min(100),
            auto_update_check: self.auto_update_check,
            file_panel_width: self.file_panel_width.clamp(260, 1200),
            open_with: self.open_with,
            file_columns: FILE_COLUMNS
                .into_iter()
                .filter(|column| self.file_columns.iter().any(|chosen| chosen == column))
                .map(str::to_owned)
                .collect(),
            file_local_panel: self.file_local_panel,
            sidebar_hidden: self.sidebar_hidden,
            tab_style: self.tab_style,
            snippet_button: self.snippet_button,
            snippet_corner: self.snippet_corner,
            bell_sound: self.bell_sound,
            bell_shake: self.bell_shake,
        }
    }
}

/// Isi yang bukan teks dibuang, supaya satu nilai aneh tidak membuat semua pengaturan kembali ke default.
fn only_strings<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<String>, D::Error> {
    let values = match Value::deserialize(deserializer)? {
        Value::Array(values) => values,
        _ => Vec::new(),
    };
    Ok(values
        .into_iter()
        .filter_map(|value| match value {
            Value::String(text) => Some(text),
            _ => None,
        })
        .collect())
}

/// Sama seperti [`only_strings`], untuk object.
fn string_map<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, String>, D::Error> {
    let entries = match Value::deserialize(deserializer)? {
        Value::Object(entries) => entries,
        _ => Map::new(),
    };
    Ok(entries
        .into_iter()
        .filter_map(|(key, value)| match value {
            Value::String(text) => Some((key, text)),
            _ => None,
        })
        .collect())
}

const MAX_SHORTCUTS: usize = 64;
const MAX_SHORTCUT_LENGTH: usize = 40;

/// Nama aksi shortcut hanya huruf.
fn shortcut_action(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_SHORTCUT_LENGTH
        && name.chars().all(|c| c.is_ascii_alphabetic())
}

/// Nama aksi hanya huruf, dan kombinasinya hanya karakter yang mungkin muncul di nama tombol.
fn shortcuts(entries: BTreeMap<String, String>) -> BTreeMap<String, String> {
    let combo = |value: &str| {
        value.len() <= MAX_SHORTCUT_LENGTH
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || r"+,.=-/;'[]\`".contains(c))
    };
    entries
        .into_iter()
        .filter(|(key, value)| shortcut_action(key) && combo(value))
        .take(MAX_SHORTCUTS)
        .collect()
}

/// Nama aksi yang sah, urut dan tanpa duplikat.
fn disabled_shortcuts(actions: Vec<String>) -> Vec<String> {
    let actions: BTreeSet<String> = actions
        .into_iter()
        .filter(|name| shortcut_action(name))
        .collect();
    actions.into_iter().take(MAX_SHORTCUTS).collect()
}

/// Path yang terlalu panjang atau berisi karakter kontrol dikosongkan, seperti batas di versi Java.
fn image_path(path: &str) -> String {
    const MAX_PATH: usize = 1024;
    let path = path.trim();
    if path.chars().count() > MAX_PATH || path.chars().any(char::is_control) {
        return String::new();
    }
    path.to_owned()
}

/// Tanpa duplikat dan terurut, seperti versi Java. Jumlah dan panjangnya dibatasi, supaya config tidak membengkak.
fn fold_keys(keys: Vec<String>) -> Vec<String> {
    const MAX_KEYS: usize = 500;
    const MAX_KEY: usize = 300;
    let keys: BTreeSet<_> = keys
        .into_iter()
        .map(|key| key.trim().to_owned())
        .filter(|key| !key.is_empty() && key.chars().count() <= MAX_KEY)
        .collect();
    keys.into_iter().take(MAX_KEYS).collect()
}

/// Namanya masuk ke CSS di antara tanda kutip, jadi hanya karakter yang wajar untuk nama font yang dipertahankan.
pub fn font_name(name: &str) -> String {
    let allowed = |c: &char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '+' | '&');
    let name: String = name.chars().filter(allowed).take(64).collect();
    name.trim().to_owned()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Config {
    /// Id tema yang dipilih. `None` = tema bawaan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(default)]
    pub settings: Settings,
    /// Versi aplikasi yang terakhir dibuka, untuk menawarkan "Yang baru" setelah diperbarui.
    #[serde(
        default,
        rename = "lastVersion",
        skip_serializing_if = "Option::is_none"
    )]
    pub last_version: Option<String>,
    /// Program editor pilihan user. Sengaja di luar [`Settings`], yang bisa diganti webview. `None` = dicari sendiri.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editor: Option<String>,
    /// Daftar editor pilihan user, berurutan. Juga di luar [`Settings`]. Kosong = memakai `editor`, atau dicari sendiri.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub editors: Vec<crate::editors::Editor>,
    /// Hook validasi untuk edit file root. `None` = bawaan; lihat [`crate::hooks`]. Hanya diubah lewat file ini.
    #[serde(
        default,
        rename = "validationHooks",
        skip_serializing_if = "Option::is_none"
    )]
    pub validation_hooks: Option<Vec<crate::hooks::Hook>>,
    /// Program yang dipilih user lewat "Buka dengan" untuk sebuah ekstensi (huruf kecil, tanpa titik). Juga di luar
    /// [`Settings`], dengan alasan yang sama.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub programs: BTreeMap<String, ProgramChoice>,
    /// Field dari versi aplikasi yang lebih baru; dipertahankan saat disimpan.
    #[serde(flatten)]
    other: Map<String, Value>,
}

/// Program untuk membuka satu jenis file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramChoice {
    /// Path program, atau id aplikasi dari Microsoft Store.
    pub id: String,
    /// Nama yang ditampilkan.
    pub label: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("Pengaturan gagal disimpan: {0}")]
    Write(#[source] io::Error),
    #[error("Pengaturan gagal dibaca, jadi tidak ditimpa: {0}")]
    Read(#[source] io::Error),
}

#[derive(Debug)]
pub struct ConfigStore {
    path: PathBuf,
    writing: Mutex<()>,
}

impl ConfigStore {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            writing: Mutex::new(()),
        }
    }

    pub fn exists(&self) -> bool {
        self.path.exists()
    }

    /// Config yang belum ada atau rusak menghasilkan nilai default, supaya aplikasi tetap bisa dibuka.
    pub fn load(&self) -> Config {
        fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Membaca, mengubah, lalu menyimpan. File yang rusak disimpan dulu sebagai `config.json.rusak`.
    pub fn update(&self, change: impl FnOnce(&mut Config)) -> Result<(), ConfigError> {
        let _guard = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut config = match fs::read(&self.path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(config) => config,
                Err(_) => {
                    fs::rename(&self.path, self.path.with_extension("json.rusak"))
                        .map_err(ConfigError::Write)?;
                    Config::default()
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => Config::default(),
            Err(error) => return Err(ConfigError::Read(error)),
        };
        change(&mut config);
        let bytes =
            serde_json::to_vec_pretty(&config).map_err(|error| ConfigError::Write(error.into()))?;
        write_atomic(&self.path, &bytes).map_err(ConfigError::Write)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perubahan_tersimpan_dan_field_tak_dikenal_dipertahankan() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, r#"{"theme":"nord","masaDepan":{"a":1}}"#).unwrap();
        let store = ConfigStore::new(path.clone());

        store.update(|c| c.theme = Some("dracula".into())).unwrap();

        assert_eq!(store.load().theme.as_deref(), Some("dracula"));
        assert!(fs::read_to_string(path).unwrap().contains("masaDepan"));
    }

    #[test]
    fn pengaturan_yang_tidak_wajar_dirapikan() {
        let json = r#"{"font":" Fira Code\"; x:url(a) ","fontSize":900,"scrollback":0,"opacity":101,
                "language":"en\" x","uiFont":"Inter\\","uiFontSize":99,"icons":"dari-versi-baru",
                "collapsedGroups":["group:B"," group:A ","group:B","",null],
                "disabledHosts":["shell:cmd"," 00000000-0000-0000-0000-0000000000aa ","shell:cmd",""],
                "shortcuts":{"injectSudo":"Ctrl+Alt+S","copy":"","bad name":"Ctrl+X","fontBigger":"Ctrl+<b>","x":1},
                "disabledShortcuts":["openManager","bad name","copy","openManager",3],
                "terminalImage":"hologram","terminalImagePath":" C:\\a.png ","terminalImageVisibility":250,
                "terminalImageBlur":101,"filePanelWidth":1,"openWith":"browser",
                "fileColumns":["group","x","size","size",1],"tabStyle":"miring",
                "snippetButton":false,"snippetCorner":"tengah"}"#;
        let settings: Settings = serde_json::from_str(json).unwrap();

        let expected = Settings {
            font: "Fira Code xurla".into(),
            font_size: 32,
            ui_font: "Inter".into(),
            ui_font_size: Some(18),
            scrollback: 100,
            backdrop: Backdrop::None,
            opacity: 100,
            language: "enx".into(),
            icons: IconPack::Line,
            collapsed_groups: vec!["group:A".into(), "group:B".into()],
            disabled_hosts: vec![
                "00000000-0000-0000-0000-0000000000aa".into(),
                "shell:cmd".into(),
            ],
            shortcuts: [("copy", ""), ("injectSudo", "Ctrl+Alt+S")]
                .map(|(action, combo)| (action.to_owned(), combo.to_owned()))
                .into(),
            disabled_shortcuts: vec!["copy".into(), "openManager".into()],
            terminal_image: TerminalImage::None,
            terminal_image_path: "C:\\a.png".into(),
            terminal_image_visibility: 100,
            terminal_image_blur: 100,
            auto_update_check: true,
            file_panel_width: 260,
            open_with: OpenWith::System,
            file_columns: vec!["size".into(), "group".into()],
            file_local_panel: false,
            sidebar_hidden: false,
            tab_style: TabStyle::Theme,
            snippet_button: false,
            snippet_corner: SnippetCorner::TopRight,
            bell_sound: true,
            bell_shake: true,
        };
        assert_eq!(settings.normalized(), expected);
        assert_eq!(Settings::default().normalized(), Settings::default());
    }

    #[test]
    fn sudut_tombol_snippet_memakai_nama_versi_java() {
        let settings: Settings =
            serde_json::from_str(r#"{"snippetCorner":"bottom-left"}"#).unwrap();
        assert_eq!(settings.snippet_corner, SnippetCorner::BottomLeft);
        assert!(
            settings.snippet_button,
            "config lama tanpa snippetButton tetap menampilkan tombol"
        );
        let json = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(json["snippetCorner"], "top-right");
    }

    #[test]
    fn config_lama_tanpa_field_bell_tetap_aktif_dan_keduanya_terpisah() {
        let settings: Settings = serde_json::from_str(r#"{"fontSize":16}"#).unwrap();
        assert!(settings.bell_sound && settings.bell_shake);

        let settings: Settings = serde_json::from_str(r#"{"bellSound":false}"#).unwrap();
        assert!(!settings.bell_sound);
        assert!(settings.bell_shake);
    }

    #[test]
    fn config_rusak_memakai_default_dan_isinya_disimpan() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, "{ rusak").unwrap();
        let store = ConfigStore::new(path);

        assert_eq!(store.load(), Config::default());
        store.update(|c| c.theme = Some("nord".into())).unwrap();

        let backup = fs::read_to_string(dir.path().join("config.json.rusak")).unwrap();
        assert_eq!(backup, "{ rusak");
        assert_eq!(store.load().theme.as_deref(), Some("nord"));
    }
}
