//! Tema aplikasi dan terminal. Format filenya sama dengan versi Java (`themes/<id>.json`), dijelaskan di `docs/TEMA.md`.
//!
//! Tema bawaan ikut di dalam aplikasi. File user dengan id yang sama menggantikannya, dan menghapus file itu
//! mengembalikan tema bawaannya.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::files::write_atomic;

pub const DEFAULT_THEME: &str = "termul-dark";

const MAX_ID: usize = 40;
const MAX_FILE: u64 = 256 * 1024;
const MAX_FILES: usize = 500;
const MAX_RADIUS: u8 = 16;
const MAX_BORDER: u8 = 4;
const MAX_FONT: usize = 60;
const ANSI_COUNT: usize = 16;

macro_rules! bundled {
    ($($id:literal),* $(,)?) => {
        &[$(($id, include_str!(concat!("../themes/", $id, ".json")))),*]
    };
}

const BUNDLED: &[(&str, &str)] = bundled![
    "termul-dark",
    "termul-light",
    "bootstrap-dark",
    "bootstrap-light",
    "campbell",
    "campbell-powershell",
    "carbon-dark",
    "carbon-light",
    "catppuccin-latte",
    "catppuccin-mocha",
    "cga",
    "dark-plus",
    "dimidium",
    "dracula",
    "everforest-dark",
    "github-dark",
    "github-light",
    "gruvbox-dark",
    "gruvbox-light",
    "ibm-5153",
    "kanagawa",
    "monokai",
    "neobrutalism-dark",
    "neobrutalism-light",
    "nord",
    "one-half-dark",
    "one-half-light",
    "ottosson",
    "rose-pine",
    "solarized-dark",
    "solarized-light",
    "tango-dark",
    "tango-light",
    "tokyo-night",
    "ubuntu",
    "vintage",
];

/// Warna `#RRGGBB`. Divalidasi karena nilainya dipakai sebagai CSS di webview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct Color(String);

impl TryFrom<String> for Color {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let valid = value.trim().strip_prefix('#').is_some_and(|digits| {
            digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit())
        });
        if valid {
            Ok(Self(value.trim().to_ascii_uppercase()))
        } else {
            let shown: String = value.chars().take(20).collect();
            Err(format!(
                "warna \"{shown}\" tidak valid, gunakan format #RRGGBB"
            ))
        }
    }
}

/// Menentukan warna UI yang tidak diisi tema.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", from = "Option<String>")]
pub enum Base {
    #[default]
    Dark,
    Light,
}

impl From<Option<String>> for Base {
    fn from(value: Option<String>) -> Self {
        match value.as_deref() {
            Some("light") => Self::Light,
            _ => Self::Dark,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPalette {
    #[serde(deserialize_with = "optional_color")]
    pub accent: Option<Color>,
    #[serde(deserialize_with = "optional_color")]
    pub background: Option<Color>,
    #[serde(deserialize_with = "optional_color")]
    pub foreground: Option<Color>,
    #[serde(deserialize_with = "optional_color")]
    pub selection: Option<Color>,
    #[serde(deserialize_with = "optional_color")]
    pub border: Option<Color>,
    /// Latar kolom input.
    #[serde(deserialize_with = "optional_color")]
    pub surface: Option<Color>,
    /// Tombol biasa, kalau gaya tombolnya `solid` atau `soft`.
    #[serde(deserialize_with = "optional_color")]
    pub secondary: Option<Color>,
    /// Tombol berbahaya dan pesan error.
    #[serde(deserialize_with = "optional_color")]
    pub danger: Option<Color>,
    /// Kelengkungan sudut dalam piksel. Tidak ada di versi Java.
    #[serde(deserialize_with = "radius")]
    pub radius: Option<u8>,
}

/// Kumpulan bentuk komponen yang menjadi titik awal. Nilainya ada di `theme.ts`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    #[default]
    Termul,
    Bootstrap,
    Carbon,
    Neobrutalism,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tabs {
    Pill,
    Underline,
    Folder,
    Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Buttons {
    Outline,
    Solid,
    Soft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fields {
    Box,
    Underline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    Compact,
    Normal,
    Spacious,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shadow {
    None,
    Soft,
    Hard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weight {
    Normal,
    Medium,
    Bold,
}

/// Bentuk komponen UI. Yang kosong mengikuti `preset`. Tidak ada di versi Java.
///
/// Sengaja pilihan tertutup, bukan CSS bebas: tema dari orang lain tidak boleh bisa menyembunyikan atau memalsukan
/// bagian UI.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Style {
    #[serde(deserialize_with = "null_as_default")]
    pub preset: Preset,
    pub tabs: Option<Tabs>,
    pub buttons: Option<Buttons>,
    pub fields: Option<Fields>,
    pub density: Option<Density>,
    pub shadow: Option<Shadow>,
    #[serde(deserialize_with = "border_width")]
    pub border_width: Option<u8>,
    /// Nama satu font yang terpasang di PC, atau "IBM Plex Sans" yang ikut di aplikasi.
    #[serde(deserialize_with = "font")]
    pub font: Option<String>,
    pub weight: Option<Weight>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalPalette {
    pub background: Color,
    pub foreground: Color,
    pub selection: Color,
    /// Tidak ada di versi Java. Kalau kosong, sama dengan `foreground`.
    #[serde(default, deserialize_with = "optional_color")]
    pub cursor: Option<Color>,
    /// 0-7 normal (hitam, merah, hijau, kuning, biru, magenta, cyan, putih), 8-15 versi terangnya.
    #[serde(deserialize_with = "ansi")]
    pub ansi: Vec<Color>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub base: Base,
    #[serde(default, deserialize_with = "null_as_default")]
    pub ui: UiPalette,
    #[serde(default, deserialize_with = "null_as_default")]
    pub style: Style,
    pub terminal: TerminalPalette,
    /// Berasal dari folder tema user.
    #[serde(skip_deserializing)]
    pub custom: bool,
}

fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

/// `null` dan teks kosong sama-sama berarti "ikut tema dasar".
fn optional_color<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Color>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .filter(|value| !value.trim().is_empty())
        .map(Color::try_from)
        .transpose()
        .map_err(serde::de::Error::custom)
}

fn radius<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u8>, D::Error> {
    clamped(deserializer, MAX_RADIUS)
}

fn border_width<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u8>, D::Error> {
    clamped(deserializer, MAX_BORDER)
}

fn clamped<'de, D: Deserializer<'de>>(deserializer: D, max: u8) -> Result<Option<u8>, D::Error> {
    let value = Option::<i64>::deserialize(deserializer)?;
    Ok(value.map(|v| u8::try_from(v.max(0)).map_or(max, |v| v.min(max))))
}

/// Nama font dipakai di CSS, jadi hanya karakter yang tidak punya arti khusus di sana yang diterima.
fn font<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    let Some(value) = Option::<String>::deserialize(deserializer)? else {
        return Ok(None);
    };
    let name = value.trim();
    if name.is_empty() {
        return Ok(None);
    }
    let allowed = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.');
    if name.chars().count() <= MAX_FONT && name.chars().all(allowed) {
        Ok(Some(name.to_owned()))
    } else {
        Err(serde::de::Error::custom(
            "font harus berupa satu nama font, tanpa koma atau tanda kutip",
        ))
    }
}

fn ansi<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Color>, D::Error> {
    let colors = Vec::<Color>::deserialize(deserializer)?;
    if colors.len() == ANSI_COUNT {
        Ok(colors)
    } else {
        Err(serde::de::Error::custom(format!(
            "ansi harus berisi tepat {ANSI_COUNT} warna, sekarang {}",
            colors.len()
        )))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
    #[error("File tidak bisa dibaca atau ditulis: {0}")]
    Io(#[from] io::Error),
    #[error("File lebih besar dari 256 KB")]
    TooLarge,
    #[error("Isi tidak valid: {0}")]
    Invalid(#[from] serde_json::Error),
    #[error("id hanya boleh huruf kecil, angka, dan tanda hubung (paling panjang 40 karakter)")]
    InvalidId,
    #[error("name tidak boleh kosong")]
    EmptyName,
    #[error("Nama file harus sama dengan id, yaitu \"{0}.json\"")]
    NameMismatch(String),
    #[error("Tema tidak ditemukan")]
    NotFound,
}

/// File tema yang dilewati, beserta alasannya untuk ditampilkan ke user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThemeProblem {
    pub file: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThemeList {
    /// Urut menurut nama.
    pub themes: Vec<Theme>,
    pub problems: Vec<ThemeProblem>,
}

/// Penanda isi folder, untuk mengetahui apakah ada file yang berubah tanpa membaca isinya.
pub type Fingerprint = Vec<(PathBuf, u64, Option<SystemTime>)>;

#[derive(Debug, Clone)]
pub struct ThemeStore {
    dir: PathBuf,
}

impl ThemeStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Tema bawaan ditambah tema user. File yang tidak valid dilewati dan dilaporkan, tidak pernah diubah atau dihapus.
    pub fn list(&self) -> ThemeList {
        let mut problems = Vec::new();
        let mut themes = BTreeMap::new();
        for (id, text) in BUNDLED {
            // Keabsahan semua tema bawaan dijaga oleh test.
            if let Ok(theme) = parse(text.as_bytes()) {
                themes.insert((*id).to_owned(), theme);
            }
        }
        for file in self.files() {
            match read_file(&file).and_then(|bytes| parse_named(&file, &bytes)) {
                Ok(mut theme) => {
                    theme.custom = true;
                    themes.insert(theme.id.clone(), theme);
                }
                Err(error) => problems.push(ThemeProblem {
                    file: file_name(&file),
                    message: error.to_string(),
                }),
            }
        }
        let mut themes: Vec<Theme> = themes.into_values().collect();
        themes.sort_by_key(|theme| theme.name.to_lowercase());
        ThemeList { themes, problems }
    }

    /// Menyalin tema ke folder user sebagai bahan tema baru. Field yang belum dikenal versi ini ikut tersalin.
    pub fn duplicate(&self, id: &str) -> Result<(String, PathBuf), ThemeError> {
        let source = self
            .list()
            .themes
            .into_iter()
            .find(|theme| theme.id == id)
            .ok_or(ThemeError::NotFound)?;
        let bytes = if source.custom {
            read_file(&self.path_of(&source.id))?
        } else {
            BUNDLED
                .iter()
                .find(|(bundled, _)| *bundled == id)
                .map(|(_, text)| text.as_bytes().to_vec())
                .ok_or(ThemeError::NotFound)?
        };
        let mut value: Value = serde_json::from_slice(without_bom(&bytes))?;

        let new_id = self.free_id(id);
        let object = value.as_object_mut().ok_or(ThemeError::NotFound)?;
        object.insert("id".into(), new_id.clone().into());
        object.insert("name".into(), format!("{} (salinan)", source.name).into());
        let path = self.path_of(&new_id);
        write_atomic(&path, &serde_json::to_vec_pretty(&value)?)?;
        Ok((new_id, path))
    }

    pub fn fingerprint(&self) -> Fingerprint {
        self.files()
            .into_iter()
            .map(|path| {
                let meta = fs::metadata(&path).ok();
                let modified = meta.as_ref().and_then(|m| m.modified().ok());
                (path, meta.map_or(0, |m| m.len()), modified)
            })
            .collect()
    }

    fn files(&self) -> Vec<PathBuf> {
        // Folder yang belum ada berarti user belum punya tema sendiri.
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json") && path.is_file())
            .take(MAX_FILES)
            .collect();
        files.sort();
        files
    }

    fn path_of(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    fn free_id(&self, id: &str) -> String {
        // Sisakan ruang untuk "-salinan" dan nomornya. Id sudah pasti ASCII.
        let stem = id.get(..24).unwrap_or(id).trim_end_matches('-');
        let base = format!("{stem}-salinan");
        let taken = |id: &str| {
            self.path_of(id).exists() || BUNDLED.iter().any(|(bundled, _)| *bundled == id)
        };
        let mut candidate = base.clone();
        let mut number = 2;
        while taken(&candidate) {
            candidate = format!("{base}-{number}");
            number += 1;
        }
        candidate
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn read_file(path: &Path) -> Result<Vec<u8>, ThemeError> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(ThemeError::TooLarge);
    }
    Ok(bytes)
}

/// Sebagian editor Windows menaruh BOM di awal file, yang ditolak parser JSON.
fn without_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)
}

fn parse(bytes: &[u8]) -> Result<Theme, ThemeError> {
    let mut theme: Theme = serde_json::from_slice(without_bom(bytes))?;
    if !is_valid_id(&theme.id) {
        return Err(ThemeError::InvalidId);
    }
    theme.name = theme.name.trim().to_owned();
    if theme.name.is_empty() {
        return Err(ThemeError::EmptyName);
    }
    Ok(theme)
}

fn parse_named(path: &Path, bytes: &[u8]) -> Result<Theme, ThemeError> {
    let theme = parse(bytes)?;
    if path
        .file_stem()
        .is_some_and(|stem| stem == theme.id.as_str())
    {
        Ok(theme)
    } else {
        Err(ThemeError::NameMismatch(theme.id))
    }
}

fn is_valid_id(id: &str) -> bool {
    id.len() <= MAX_ID
        && id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tempfile::TempDir;

    use super::*;

    fn store() -> (TempDir, ThemeStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = ThemeStore::new(dir.path().join("themes"));
        fs::create_dir(&store.dir).unwrap();
        (dir, store)
    }

    fn sample(id: &str, name: &str) -> Value {
        json!({
            "id": id, "name": name, "base": "dark",
            "ui": { "accent": "#3b82f6", "background": null, "border": " " },
            "style": { "preset": "carbon", "tabs": null, "font": " " },
            "terminal": {
                "background": "#1e1e1e", "foreground": "#d4d4d4", "selection": "#264f78",
                "ansi": vec!["#abcdef"; 16], "backgroundImage": "C:/laut.png"
            }
        })
    }

    fn write(store: &ThemeStore, file: &str, value: &Value) {
        fs::write(store.dir.join(file), value.to_string()).unwrap();
    }

    fn find(store: &ThemeStore, id: &str) -> Option<Theme> {
        store.list().themes.into_iter().find(|t| t.id == id)
    }

    fn problem(store: &ThemeStore) -> String {
        let problems = store.list().problems;
        assert_eq!(problems.len(), 1, "{problems:?}");
        problems[0].message.clone()
    }

    #[test]
    fn semua_tema_bawaan_valid_dan_terdaftar() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("themes");
        assert_eq!(fs::read_dir(dir).unwrap().count(), BUNDLED.len());
        for (id, text) in BUNDLED {
            let theme = parse(text.as_bytes()).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert_eq!(theme.id, *id);
        }
        assert!(BUNDLED.iter().any(|(id, _)| *id == DEFAULT_THEME));
    }

    #[test]
    fn folder_belum_ada_tetap_memberi_tema_bawaan() {
        let list = ThemeStore::new(PathBuf::from("tidak-ada")).list();

        assert_eq!(list.themes.len(), BUNDLED.len());
        assert!(list.problems.is_empty());
    }

    #[test]
    fn tema_user_dibaca_dan_warnanya_dinormalkan() {
        let (_dir, store) = store();
        write(&store, "laut.json", &sample("laut", " Laut "));

        let theme = find(&store, "laut").unwrap();

        assert!(theme.custom);
        assert_eq!(theme.name, "Laut");
        assert_eq!(theme.ui.accent, Some(Color("#3B82F6".into())));
        assert_eq!(theme.ui.background, None);
        assert_eq!(theme.ui.border, None);
        assert_eq!(theme.terminal.cursor, None);
    }

    #[test]
    fn tema_user_menggantikan_bawaan_dengan_id_sama() {
        let (_dir, store) = store();
        write(&store, "nord.json", &sample("nord", "Nord punyaku"));
        assert_eq!(find(&store, "nord").unwrap().name, "Nord punyaku");

        fs::remove_file(store.dir.join("nord.json")).unwrap();
        assert!(!find(&store, "nord").unwrap().custom);
    }

    #[test]
    fn daftar_urut_menurut_nama_tanpa_membedakan_huruf_besar() {
        let (_dir, store) = store();
        write(&store, "a.json", &sample("a", "zebra"));
        write(&store, "b.json", &sample("b", "Aaa"));

        let themes = store.list().themes;

        assert_eq!(themes.first().unwrap().id, "b");
        assert_eq!(themes.last().unwrap().id, "a");
    }

    #[test]
    fn file_rusak_dilaporkan_tanpa_mengganggu_yang_lain() {
        let (_dir, store) = store();
        write(&store, "ok.json", &sample("ok", "Ok"));
        fs::write(store.dir.join("rusak.json"), "{ bukan json").unwrap();

        assert!(find(&store, "ok").is_some());
        assert_eq!(store.list().problems[0].file, "rusak.json");
        assert!(store.dir.join("rusak.json").exists());
    }

    #[test]
    fn kesalahan_isi_dijelaskan() {
        let cases = [
            ("/terminal/foreground", json!("merah"), "#RRGGBB"),
            // Nilai yang bisa menyisipkan CSS harus ditolak.
            ("/ui/accent", json!("#fff;}*{x:url(//a)"), "#RRGGBB"),
            ("/terminal/ansi", json!(["#000000"]), "16 warna"),
            ("/style/tabs", json!("miring"), "`underline`"),
            (
                "/style/font",
                json!("Arial\"; x: url(//a)"),
                "satu nama font",
            ),
            ("/name", json!("  "), "name"),
            ("/id", json!("../config"), "id hanya boleh"),
            ("/id", json!("lain"), "lain.json"),
        ];
        for (pointer, value, expected) in cases {
            let (_dir, store) = store();
            let mut theme = sample("x", "X");
            *theme.pointer_mut(pointer).unwrap() = value;
            write(&store, "x.json", &theme);

            let message = problem(&store);
            assert!(message.contains(expected), "{pointer}: {message}");
        }
    }

    #[test]
    fn nilai_longgar_mengikuti_versi_java() {
        let mut theme = sample("x", "X");
        theme["base"] = json!("aneh");
        theme["ui"] = Value::Null;
        let parsed = parse(theme.to_string().as_bytes()).unwrap();
        assert_eq!(parsed.base, Base::Dark);
        assert_eq!(parsed.ui, UiPalette::default());

        theme["ui"] = json!({ "radius": 900 });
        let with_bom = [b"\xEF\xBB\xBF".as_slice(), theme.to_string().as_bytes()].concat();
        assert_eq!(parse(&with_bom).unwrap().ui.radius, Some(MAX_RADIUS));
    }

    #[test]
    fn gaya_dibaca_dan_tema_tanpa_gaya_memakai_preset_termul() {
        let mut theme = sample("x", "X");
        theme["style"] = json!({
            "preset": "bootstrap", "tabs": "underline", "borderWidth": 99, "font": "IBM Plex Sans"
        });
        let style = parse(theme.to_string().as_bytes()).unwrap().style;
        assert_eq!(style.preset, Preset::Bootstrap);
        assert_eq!(style.tabs, Some(Tabs::Underline));
        assert_eq!(style.buttons, None);
        assert_eq!(style.border_width, Some(MAX_BORDER));
        assert_eq!(style.font.as_deref(), Some("IBM Plex Sans"));

        for empty in [Value::Null, json!({ "preset": null })] {
            theme["style"] = empty;
            let style = parse(theme.to_string().as_bytes()).unwrap().style;
            assert_eq!(style, Style::default());
        }
    }

    #[test]
    fn file_terlalu_besar_ditolak() {
        let (_dir, store) = store();
        fs::write(store.dir.join("x.json"), vec![b' '; MAX_FILE as usize + 1]).unwrap();

        assert!(problem(&store).contains("256 KB"));
    }

    #[test]
    fn duplikat_mendapat_id_unik_dan_mempertahankan_field_lain() {
        let (_dir, store) = store();
        write(&store, "laut.json", &sample("laut", "Laut"));

        let (first, path) = store.duplicate("laut").unwrap();
        let (second, _) = store.duplicate("laut").unwrap();

        assert_eq!(
            (first.as_str(), second.as_str()),
            ("laut-salinan", "laut-salinan-2")
        );
        assert_eq!(find(&store, &first).unwrap().name, "Laut (salinan)");
        assert!(fs::read_to_string(path).unwrap().contains("C:/laut.png"));
    }

    #[test]
    fn bawaan_bisa_diduplikat_walau_folder_belum_ada() {
        let dir = tempfile::tempdir().unwrap();
        let store = ThemeStore::new(dir.path().join("baru"));

        let (id, _) = store.duplicate("dracula").unwrap();

        assert!(find(&store, &id).unwrap().custom);
        assert!(matches!(store.duplicate("../x"), Err(ThemeError::NotFound)));
    }

    #[test]
    fn fingerprint_berubah_saat_file_berubah() {
        let (_dir, store) = store();
        let empty = store.fingerprint();
        write(&store, "a.json", &sample("a", "A"));
        let one = store.fingerprint();
        write(&store, "a.json", &sample("a", "Nama lebih panjang"));

        assert_ne!(empty, one);
        assert_ne!(one, store.fingerprint());
    }
}
