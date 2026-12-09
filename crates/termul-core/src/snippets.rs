//! Snippet: perintah tersimpan yang bisa ditempel ke terminal (`snippets.json`).
//!
//! Formatnya sama dengan `snippets.json` dan file ekspor TermUL Java (version 2, juga dipakai TermUL mobile), ditambah
//! `remembered`: nilai variabel terakhir per host. Format lama versi Java (`format: 1`) juga dibaca.
//!
//! Perintah boleh beberapa baris, tetapi tanpa karakter kontrol lain (ESC, Tab, CR, ...), supaya snippet atau file
//! impor tidak bisa mengirim urutan escape atau tombol tersembunyi. Snippet bukan tempat secret: isinya teks biasa.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::{fs, io};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::files::write_atomic;
use crate::json::or_default;

pub const MAX_TITLE: usize = 80;
pub const MAX_COMMAND: usize = 8000;
pub const MAX_VARIABLE_VALUE: usize = 500;
pub const MAX_CATEGORY_NAME: usize = 24;
/// Batas id kategori dari file; id dari nama dibuat jauh lebih pendek.
const MAX_CATEGORY_ID: usize = 80;
/// Jauh di atas pemakaian wajar, supaya file yang salah pilih tidak dimuat seluruhnya.
pub const MAX_FILE: u64 = 8 * 1024 * 1024;
const MAX_SNIPPETS: usize = 2000;

const VERSION: u32 = 2;
const PASTE_START: &str = "\u{1b}[200~";
const PASTE_END: &str = "\u{1b}[201~";

#[derive(Debug, thiserror::Error)]
pub enum SnippetError {
    #[error("Judul snippet wajib diisi")]
    TitleMissing,
    #[error("Judul snippet paling panjang {MAX_TITLE} karakter")]
    TitleTooLong,
    #[error("Perintah snippet wajib diisi")]
    CommandMissing,
    #[error("Perintah snippet paling panjang {MAX_COMMAND} karakter")]
    CommandTooLong,
    #[error(
        "Snippet tidak boleh berisi karakter kontrol seperti Tab atau ESC; hanya baris baru yang diizinkan"
    )]
    ControlCharacter,
    #[error("Grup snippet wajib diisi")]
    GroupMissing,
    #[error("Nama host snippet wajib diisi")]
    HostMissing,
    #[error("Nama kategori wajib diisi")]
    CategoryMissing,
    #[error("Nama kategori paling panjang {MAX_CATEGORY_NAME} karakter")]
    CategoryTooLong,
    #[error("Nama kategori sudah dipakai")]
    CategoryTaken,
    #[error("Kategori tidak ditemukan")]
    CategoryNotFound,
    #[error("Snippet tidak ditemukan")]
    NotFound,
    #[error("Snippet terlalu banyak (paling banyak {MAX_SNIPPETS})")]
    TooMany,
    #[error("Bukan file snippet TermUL")]
    NotSnippets,
    #[error("Snippet gagal dibaca: {0}")]
    Read(#[source] io::Error),
    #[error("Snippet gagal disimpan: {0}")]
    Write(#[source] io::Error),
}

/// Host tempat snippet berlaku.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Scope {
    #[default]
    All,
    /// Grup host beserta subgrupnya, misalnya `Prod/DB`.
    Group { path: String },
    /// Satu host, berdasarkan nama profil tanpa membedakan huruf besar/kecil.
    Host { name: String },
}

impl Scope {
    fn checked(self) -> Result<Self, SnippetError> {
        match self {
            Self::All => Ok(Self::All),
            Self::Group { path } => match normalize_group(&path) {
                path if path.is_empty() => Err(SnippetError::GroupMissing),
                path if path.contains(char::is_control) => Err(SnippetError::ControlCharacter),
                path => Ok(Self::Group { path }),
            },
            Self::Host { name } => match name.trim() {
                "" => Err(SnippetError::HostMissing),
                name if name.contains(char::is_control) => Err(SnippetError::ControlCharacter),
                name => Ok(Self::Host {
                    name: name.to_owned(),
                }),
            },
        }
    }

    pub fn applies_to(&self, host_name: &str, host_group: &str) -> bool {
        match self {
            Self::All => true,
            Self::Group { path } => {
                let group = normalize_group(host_group);
                group == *path || group.starts_with(&format!("{path}/"))
            }
            Self::Host { name } => name.to_lowercase() == host_name.trim().to_lowercase(),
        }
    }
}

/// Sama dengan normalisasi grup profil: ` a // b\c/ ` menjadi `a/b/c`.
fn normalize_group(group: &str) -> String {
    group
        .split(['/', '\\'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub id: Uuid,
    pub title: String,
    /// Baris dipisah `\n`, tanpa baris baru di awal dan akhir.
    pub command: String,
    /// Kirim Enter di akhir, jadi snippet langsung berjalan. Di file: perintah diakhiri baris baru.
    pub enter: bool,
    /// Id kategori; kosong berarti tanpa kategori.
    pub category: String,
    pub favorite: bool,
    /// Ditandai berbahaya oleh user. Lihat juga [`Snippet::danger`].
    pub dangerous: bool,
    pub scope: Scope,
    /// Nilai bawaan variabel `${nama}`, boleh tidak lengkap.
    pub variables: BTreeMap<String, String>,
}

impl Snippet {
    /// Merapikan dan memeriksa isinya. Nilai variabel bawaan yang tidak valid dibuang.
    pub fn checked(mut self) -> Result<Self, SnippetError> {
        self.title = self.title.trim().to_owned();
        let command = self.command.replace("\r\n", "\n").replace('\r', "\n");
        let trimmed = command.trim_end();
        if !trimmed.trim_start().is_empty() && command[trimmed.len()..].contains('\n') {
            self.enter = true;
        }
        self.command = command.trim().to_owned();
        self.category = self.category.trim().to_owned();
        self.scope = self.scope.checked()?;
        if self.title.is_empty() {
            return Err(SnippetError::TitleMissing);
        }
        if self.title.chars().count() > MAX_TITLE {
            return Err(SnippetError::TitleTooLong);
        }
        if self.command.is_empty() {
            return Err(SnippetError::CommandMissing);
        }
        if self.command.chars().count() > MAX_COMMAND {
            return Err(SnippetError::CommandTooLong);
        }
        let command_has_control = self.command.chars().any(|c| c != '\n' && c.is_control());
        if command_has_control
            || self.title.contains(char::is_control)
            || self.category.contains(char::is_control)
            || self.category.chars().count() > MAX_CATEGORY_ID
        {
            return Err(SnippetError::ControlCharacter);
        }
        self.variables
            .retain(|name, value| is_variable_name(name) && is_variable_value(value));
        Ok(self)
    }

    /// Alasan snippet ini dikonfirmasi dulu: pola perintah berbahaya, atau `None` kalau hanya ditandai user.
    pub fn danger(&self) -> Option<Danger> {
        match detect_danger(&self.command) {
            Some(pattern) => Some(Danger::Pattern(pattern)),
            None if self.dangerous => Some(Danger::Marked),
            None => None,
        }
    }

    /// Nama variabel di perintahnya, urut kemunculan pertama.
    pub fn variable_names(&self) -> Vec<String> {
        variable_names(&self.command)
    }

    /// Perintah seperti di file: diakhiri baris baru kalau langsung berjalan.
    fn command_with_enter(&self) -> String {
        if self.enter {
            format!("{}\n", self.command)
        } else {
            self.command.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "pattern", rename_all = "camelCase")]
pub enum Danger {
    Marked,
    /// Label pola yang cocok, misalnya `rm -rf`.
    Pattern(&'static str),
}

/// Karakter kata untuk `\b` di pola: huruf, angka, dan `_` ASCII.
fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Awal setiap kemunculan `word` (huruf kecil) yang didahului batas kata. `text` sudah huruf kecil kalau perlu.
fn starts_of<'a>(text: &'a str, word: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    text.match_indices(word).filter_map(move |(at, _)| {
        let before = text[..at].chars().next_back();
        (!before.is_some_and(is_word)).then(|| &text[at + word.len()..])
    })
}

/// Sisa teks setelah satu spasi atau lebih, atau `None` kalau tidak diawali spasi.
fn after_space(text: &str) -> Option<&str> {
    let rest = text.trim_start();
    (rest.len() < text.len()).then_some(rest)
}

fn ends_word(text: &str) -> bool {
    !text.chars().next().is_some_and(is_word)
}

/// Pola perintah yang bisa menghapus data atau menghentikan layanan. Pengaman tambahan, bukan daftar lengkap.
pub fn detect_danger(command: &str) -> Option<&'static str> {
    let lower = command.to_ascii_lowercase();
    let rm_rf = starts_of(command, "rm").any(|rest| {
        after_space(rest)
            .and_then(|rest| rest.strip_prefix('-'))
            .is_some_and(|rest| {
                let flags: String = rest.chars().take_while(char::is_ascii_alphabetic).collect();
                flags.contains(['r', 'R']) && flags.contains('f')
            })
    });
    if rm_rf {
        return Some("rm -rf");
    }
    if starts_of(command, "dd").any(|rest| after_space(rest).is_some_and(|r| r.starts_with("if=")))
    {
        return Some("dd");
    }
    if starts_of(command, "mkfs").next().is_some() {
        return Some("mkfs");
    }
    let stops = ["shutdown", "reboot", "poweroff", "halt"];
    if stops
        .iter()
        .any(|word| starts_of(command, word).any(ends_word))
    {
        return Some("shutdown / reboot");
    }
    let chmod = command.match_indices("chmod").any(|(at, _)| {
        after_space(&command[at + 5..])
            .and_then(|rest| rest.strip_prefix("-R"))
            .and_then(after_space)
            .is_some_and(|rest| rest.starts_with("777"))
    });
    if chmod {
        return Some("chmod -R 777");
    }
    let followed_by = |word: &'static str, objects: &'static [&'static str]| {
        starts_of(&lower, word).any(|rest| {
            after_space(rest).is_some_and(|rest| {
                objects
                    .iter()
                    .any(|object| rest.strip_prefix(object).is_some_and(ends_word))
            })
        })
    };
    if followed_by("drop", &["database", "table", "schema"]) {
        return Some("DROP");
    }
    if followed_by("truncate", &["table"]) {
        return Some("TRUNCATE");
    }
    None
}

/// Nama variabel: huruf, angka, `_`, tidak diawali angka.
pub fn is_variable_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(is_word)
}

/// Nilai yang boleh dipakai: tidak kosong, satu baris, tanpa karakter kontrol, dan tidak terlalu panjang.
pub fn is_variable_value(value: &str) -> bool {
    !value.trim().is_empty()
        && value.chars().count() <= MAX_VARIABLE_VALUE
        && !value.contains(char::is_control)
}

/// Setiap `${nama}` di `command`: posisi awal, posisi setelahnya, dan namanya.
fn variables_in(command: &str) -> impl Iterator<Item = (usize, usize, &str)> {
    command.match_indices("${").filter_map(|(at, _)| {
        let rest = &command[at + 2..];
        let end = rest.find('}')?;
        let name = &rest[..end];
        is_variable_name(name).then_some((at, at + 2 + end + 1, name))
    })
}

pub fn variable_names(command: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (_, _, name) in variables_in(command) {
        if !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    names
}

/// Variabel yang belum diisi atau nilainya tidak valid, urut kemunculan.
pub fn missing_variables(command: &str, values: &BTreeMap<String, String>) -> Vec<String> {
    variable_names(command)
        .into_iter()
        .filter(|name| !values.get(name).is_some_and(|v| is_variable_value(v)))
        .collect()
}

/// Mengganti setiap `${nama}` dengan nilainya; yang belum diisi atau tidak valid dibiarkan apa adanya.
pub fn resolve(command: &str, values: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(command.len());
    let mut done = 0;
    for (start, end, name) in variables_in(command) {
        if start < done {
            continue;
        }
        if let Some(value) = values.get(name).filter(|v| is_variable_value(v)) {
            out.push_str(&command[done..start]);
            out.push_str(value);
            done = end;
        }
    }
    out.push_str(&command[done..]);
    out
}

/// Teks yang dikirim ke shell. Baris baru dikirim sebagai CR seperti paste biasa. Beberapa baris dibungkus bracketed
/// paste kalau shell memintanya, sehingga semua baris menunggu di prompt.
pub fn payload(resolved: &str, enter: bool, bracketed_paste: bool) -> Result<String, SnippetError> {
    if resolved.chars().any(|c| c != '\n' && c.is_control()) {
        return Err(SnippetError::ControlCharacter);
    }
    let mut text = resolved.replace('\n', "\r");
    if bracketed_paste && resolved.contains('\n') {
        text = format!("{PASTE_START}{text}{PASTE_END}");
    }
    if enter {
        text.push('\r');
    }
    Ok(text)
}

/// Baris awal langsung berjalan tanpa Enter dari user, padahal snippet tidak meminta Enter.
pub fn runs_early(resolved: &str, enter: bool, bracketed_paste: bool) -> bool {
    !enter && !bracketed_paste && resolved.contains('\n')
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
}

/// Nilai variabel terakhir: per host, lalu per snippet.
pub type Remembered = BTreeMap<String, BTreeMap<Uuid, BTreeMap<String, String>>>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snippets {
    /// Urutan manual; snippet baru di depan.
    pub snippets: Vec<Snippet>,
    pub categories: Vec<Category>,
    pub remembered: Remembered,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub added: usize,
    /// Id yang sudah ada; isinya tidak ditimpa.
    pub existing: usize,
    pub categories_added: usize,
}

impl Snippets {
    pub fn find(&self, id: Uuid) -> Option<&Snippet> {
        self.snippets.iter().find(|snippet| snippet.id == id)
    }

    pub fn for_host<'a>(
        &'a self,
        name: &'a str,
        group: &'a str,
    ) -> impl Iterator<Item = &'a Snippet> {
        self.snippets
            .iter()
            .filter(move |snippet| snippet.scope.applies_to(name, group))
    }

    /// Menambah di depan, atau mengganti di tempatnya kalau id-nya sudah ada.
    pub fn save(&mut self, snippet: Snippet) -> Result<Snippet, SnippetError> {
        let mut snippet = snippet.checked()?;
        if !self.categories.iter().any(|c| c.id == snippet.category) {
            snippet.category.clear();
        }
        match self.snippets.iter().position(|s| s.id == snippet.id) {
            Some(at) => self.snippets[at] = snippet.clone(),
            None if self.snippets.len() >= MAX_SNIPPETS => return Err(SnippetError::TooMany),
            None => self.snippets.insert(0, snippet.clone()),
        }
        Ok(snippet)
    }

    pub fn delete(&mut self, id: Uuid) {
        self.snippets.retain(|snippet| snippet.id != id);
        for per_snippet in self.remembered.values_mut() {
            per_snippet.remove(&id);
        }
        self.remembered
            .retain(|_, per_snippet| !per_snippet.is_empty());
    }

    pub fn set_favorite(&mut self, id: Uuid, favorite: bool) -> Result<(), SnippetError> {
        let snippet = self.snippets.iter_mut().find(|s| s.id == id);
        snippet.ok_or(SnippetError::NotFound)?.favorite = favorite;
        Ok(())
    }

    /// Memindah snippet ke posisi `to` di urutan manual; posisi di luar batas berarti ujung daftar.
    pub fn move_snippet(&mut self, id: Uuid, to: usize) {
        if let Some(from) = self.snippets.iter().position(|s| s.id == id) {
            let snippet = self.snippets.remove(from);
            let to = to.min(self.snippets.len());
            self.snippets.insert(to, snippet);
        }
    }

    /// Masalah pada nama kategori baru atau nama pengganti. `own` adalah kategori yang sedang diganti namanya.
    pub fn category_problem(&self, name: &str, own: Option<&str>) -> Option<SnippetError> {
        let name = name.trim();
        if name.is_empty() {
            return Some(SnippetError::CategoryMissing);
        }
        if name.chars().count() > MAX_CATEGORY_NAME {
            return Some(SnippetError::CategoryTooLong);
        }
        if name.contains(char::is_control) {
            return Some(SnippetError::ControlCharacter);
        }
        let taken = self.categories.iter().any(|category| {
            Some(category.id.as_str()) != own && category.name.to_lowercase() == name.to_lowercase()
        });
        taken.then_some(SnippetError::CategoryTaken)
    }

    /// Kategori baru di urutan terakhir.
    pub fn add_category(&mut self, name: &str) -> Result<Category, SnippetError> {
        if let Some(problem) = self.category_problem(name, None) {
            return Err(problem);
        }
        let name = name.trim();
        let category = Category {
            id: self.unique_category_id(name),
            name: name.to_owned(),
        };
        self.categories.push(category.clone());
        Ok(category)
    }

    /// Mengganti nama; id tetap, supaya file ekspor dan impor tetap cocok.
    pub fn rename_category(&mut self, id: &str, name: &str) -> Result<(), SnippetError> {
        if let Some(problem) = self.category_problem(name, Some(id)) {
            return Err(problem);
        }
        let category = self.categories.iter_mut().find(|c| c.id == id);
        category.ok_or(SnippetError::CategoryNotFound)?.name = name.trim().to_owned();
        Ok(())
    }

    /// Menggeser kategori `delta` posisi (−1 naik, +1 turun); diam di ujung.
    pub fn move_category(&mut self, id: &str, delta: isize) {
        let Some(from) = self.categories.iter().position(|c| c.id == id) else {
            return;
        };
        let to = from
            .checked_add_signed(delta)
            .filter(|to| *to < self.categories.len());
        if let Some(to) = to {
            let category = self.categories.remove(from);
            self.categories.insert(to, category);
        }
    }

    /// Menghapus kategori. Snippet di dalamnya pindah ke tanpa kategori; hasilnya jumlah snippet yang dipindah.
    pub fn delete_category(&mut self, id: &str) -> usize {
        let before = self.categories.len();
        self.categories.retain(|category| category.id != id);
        if self.categories.len() == before {
            return 0;
        }
        let mut moved = 0;
        for snippet in self.snippets.iter_mut().filter(|s| s.category == id) {
            snippet.category.clear();
            moved += 1;
        }
        moved
    }

    /// Id dari nama: huruf kecil, selain huruf dan angka menjadi `-`, diberi akhiran angka kalau sudah dipakai.
    fn unique_category_id(&self, name: &str) -> String {
        let lower = name.to_lowercase();
        let parts: Vec<&str> = lower
            .split(|c: char| !c.is_alphanumeric())
            .filter(|part| !part.is_empty())
            .collect();
        let base = match parts.join("-") {
            base if base.is_empty() => "kategori".to_owned(),
            base => base,
        };
        let taken = |id: &str| self.categories.iter().any(|c| c.id == id);
        let mut candidate = base.clone();
        let mut n = 2;
        while taken(&candidate) {
            candidate = format!("{base}-{n}");
            n += 1;
        }
        candidate
    }

    pub fn remembered(&self, host: &str, snippet: Uuid) -> BTreeMap<String, String> {
        self.remembered
            .get(host)
            .and_then(|per_snippet| per_snippet.get(&snippet))
            .cloned()
            .unwrap_or_default()
    }

    /// Mengingat nilai variabel yang valid untuk host ini. Hasilnya `false` kalau tidak ada yang berubah.
    pub fn remember(
        &mut self,
        host: &str,
        snippet: Uuid,
        values: &BTreeMap<String, String>,
    ) -> bool {
        let Some(found) = self.find(snippet) else {
            return false;
        };
        let names = found.variable_names();
        let clean: BTreeMap<String, String> = values
            .iter()
            .filter(|(name, value)| names.contains(name) && is_variable_value(value))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        if clean.is_empty() || clean == self.remembered(host, snippet) {
            return false;
        }
        self.remembered
            .entry(host.to_owned())
            .or_default()
            .insert(snippet, clean);
        true
    }

    /// File ekspor (version 2). Tidak pernah berisi nilai variabel yang diingat per host.
    ///
    /// `extras`: sertakan cakupan host, tanda berbahaya, dan nilai bawaan variabel. `all_categories`: semua kategori,
    /// bukan hanya yang dipakai snippet yang diekspor.
    pub fn export(&self, ids: &[Uuid], extras: bool, all_categories: bool) -> Vec<u8> {
        let chosen: Vec<&Snippet> = self
            .snippets
            .iter()
            .filter(|s| ids.contains(&s.id))
            .collect();
        let used: HashSet<&str> = chosen.iter().map(|s| s.category.as_str()).collect();
        let file = FileJson {
            version: VERSION,
            categories: self
                .categories
                .iter()
                .filter(|category| all_categories || used.contains(category.id.as_str()))
                .cloned()
                .collect(),
            snippets: chosen
                .into_iter()
                .map(|snippet| {
                    let mut json = SnippetJson::from(snippet);
                    if !extras {
                        json.applies_to = None;
                        json.dangerous = None;
                        json.variables = None;
                    }
                    json
                })
                .collect(),
            remembered: Remembered::new(),
        };
        serde_json::to_vec_pretty(&file).unwrap_or_default()
    }

    /// Menggabungkan file snippet (TermUL Java, mobile, atau ekspor): snippet dan kategori yang id-nya belum ada
    /// ditambahkan di belakang, yang sudah ada tidak ditimpa. Kalau ada yang tidak valid, tidak ada yang diubah.
    pub fn merge(&mut self, file: &[u8]) -> Result<ImportReport, SnippetError> {
        let other = parse(file)?;
        let mut next = self.clone();
        let mut report = ImportReport::default();
        for category in other.categories {
            if !next.categories.iter().any(|c| c.id == category.id) {
                next.categories.push(category);
                report.categories_added += 1;
            }
        }
        for mut snippet in other.snippets {
            if next.find(snippet.id).is_some() {
                report.existing += 1;
                continue;
            }
            if !next.categories.iter().any(|c| c.id == snippet.category) {
                snippet.category.clear();
            }
            if next.snippets.len() >= MAX_SNIPPETS {
                return Err(SnippetError::TooMany);
            }
            for (host, per_snippet) in &other.remembered {
                if let Some(values) = per_snippet.get(&snippet.id) {
                    next.remembered
                        .entry(host.clone())
                        .or_default()
                        .insert(snippet.id, values.clone());
                }
            }
            next.snippets.push(snippet);
            report.added += 1;
        }
        *self = next;
        Ok(report)
    }

    fn to_file(&self) -> Vec<u8> {
        let file = FileJson {
            version: VERSION,
            categories: self.categories.clone(),
            snippets: self.snippets.iter().map(SnippetJson::from).collect(),
            remembered: self.remembered.clone(),
        };
        serde_json::to_vec_pretty(&file).unwrap_or_default()
    }
}

// --- format file ---

/// Versi Java menulis daftar yang tidak dipakai sebagai `null`, misalnya `{"hosts": ["web"], "folders": null}`.
#[derive(Debug, Default, Serialize, Deserialize)]
struct AppliesTo {
    #[serde(
        default,
        deserialize_with = "or_default",
        skip_serializing_if = "Vec::is_empty"
    )]
    hosts: Vec<String>,
    #[serde(
        default,
        deserialize_with = "or_default",
        skip_serializing_if = "Vec::is_empty"
    )]
    folders: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SnippetJson {
    id: Uuid,
    title: String,
    command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    category: Option<String>,
    #[serde(default, deserialize_with = "or_default")]
    favorite: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    applies_to: Option<AppliesTo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dangerous: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    variables: Option<BTreeMap<String, String>>,
}

impl From<&Snippet> for SnippetJson {
    fn from(snippet: &Snippet) -> Self {
        let applies_to = match &snippet.scope {
            Scope::All => None,
            Scope::Group { path } => Some(AppliesTo {
                hosts: Vec::new(),
                folders: vec![path.clone()],
            }),
            Scope::Host { name } => Some(AppliesTo {
                hosts: vec![name.clone()],
                folders: Vec::new(),
            }),
        };
        Self {
            id: snippet.id,
            title: snippet.title.clone(),
            command: snippet.command_with_enter(),
            category: (!snippet.category.is_empty()).then(|| snippet.category.clone()),
            favorite: snippet.favorite,
            applies_to,
            dangerous: snippet.dangerous.then_some(true),
            variables: (!snippet.variables.is_empty()).then(|| snippet.variables.clone()),
        }
    }
}

impl SnippetJson {
    fn into_snippet(self) -> Result<Snippet, SnippetError> {
        let applies_to = self.applies_to.unwrap_or_default();
        let scope = match (applies_to.hosts.first(), applies_to.folders.first()) {
            (Some(name), _) => Scope::Host { name: name.clone() },
            (None, Some(path)) if !normalize_group(path).is_empty() => {
                Scope::Group { path: path.clone() }
            }
            _ => Scope::All,
        };
        Snippet {
            id: self.id,
            title: self.title,
            command: self.command,
            enter: false,
            category: self.category.unwrap_or_default(),
            favorite: self.favorite,
            dangerous: self.dangerous.unwrap_or(false),
            scope,
            variables: self.variables.unwrap_or_default(),
        }
        .checked()
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct FileJson {
    version: u32,
    #[serde(default, deserialize_with = "or_default")]
    categories: Vec<Category>,
    #[serde(default, deserialize_with = "or_default")]
    snippets: Vec<SnippetJson>,
    #[serde(
        default,
        deserialize_with = "or_default",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    remembered: Remembered,
}

/// Format lama versi Java: satu baris, berlaku untuk grup host.
#[derive(Debug, Deserialize)]
struct LegacyFile {
    #[allow(dead_code, reason = "hanya penanda format")]
    format: u32,
    #[serde(default, deserialize_with = "or_default")]
    snippets: Vec<LegacySnippet>,
}

#[derive(Debug, Deserialize)]
struct LegacySnippet {
    id: Uuid,
    name: String,
    command: String,
    #[serde(default, deserialize_with = "or_default")]
    group: String,
}

fn parse(file: &[u8]) -> Result<Snippets, SnippetError> {
    let value: serde_json::Value =
        serde_json::from_slice(file).map_err(|_| SnippetError::NotSnippets)?;
    if value.get("version").is_none() && value.get("format").is_some() {
        return parse_legacy(value);
    }
    let json: FileJson = serde_json::from_value(value).map_err(|_| SnippetError::NotSnippets)?;
    let mut categories: Vec<Category> = Vec::new();
    for category in json.categories {
        let id = category.id.trim().to_owned();
        let name = category.name.trim().to_owned();
        let valid = !id.is_empty()
            && !name.is_empty()
            && id.chars().count() <= MAX_CATEGORY_ID
            && name.chars().count() <= MAX_CATEGORY_ID
            && !id.contains(char::is_control)
            && !name.contains(char::is_control);
        if !valid {
            return Err(SnippetError::NotSnippets);
        }
        if !categories.iter().any(|known| known.id == id) {
            categories.push(Category { id, name });
        }
    }
    let mut snippets: Vec<Snippet> = Vec::new();
    for snippet in json.snippets {
        let snippet = snippet.into_snippet()?;
        if snippets.iter().any(|known| known.id == snippet.id) {
            continue;
        }
        if snippets.len() >= MAX_SNIPPETS {
            return Err(SnippetError::TooMany);
        }
        snippets.push(snippet);
    }
    let mut remembered = json.remembered;
    for per_snippet in remembered.values_mut() {
        for values in per_snippet.values_mut() {
            values.retain(|name, value| is_variable_name(name) && is_variable_value(value));
        }
        per_snippet.retain(|id, values| !values.is_empty() && snippets.iter().any(|s| s.id == *id));
    }
    remembered.retain(|_, per_snippet| !per_snippet.is_empty());
    Ok(Snippets {
        snippets,
        categories,
        remembered,
    })
}

fn parse_legacy(value: serde_json::Value) -> Result<Snippets, SnippetError> {
    let legacy: LegacyFile =
        serde_json::from_value(value).map_err(|_| SnippetError::NotSnippets)?;
    let mut snippets = Vec::new();
    for old in legacy.snippets {
        if old.command.trim().contains('\n') {
            return Err(SnippetError::ControlCharacter);
        }
        let path = normalize_group(&old.group);
        let scope = if path.is_empty() {
            Scope::All
        } else {
            Scope::Group { path }
        };
        let snippet = Snippet {
            id: old.id,
            title: old.name,
            command: old.command,
            enter: false,
            category: String::new(),
            favorite: false,
            dangerous: false,
            scope,
            variables: BTreeMap::new(),
        };
        snippets.push(snippet.checked()?);
    }
    snippets.sort_by_key(|snippet| snippet.title.to_lowercase());
    Ok(Snippets {
        snippets,
        ..Snippets::default()
    })
}

/// `snippets.json`. Setiap perubahan dibaca ulang dari disk lalu ditulis atomic.
#[derive(Debug)]
pub struct SnippetStore {
    path: PathBuf,
    writing: Mutex<()>,
}

impl SnippetStore {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            writing: Mutex::new(()),
        }
    }

    /// Kosong kalau belum ada. File yang rusak disisihkan sebagai `snippets.json.rusak`, supaya isinya tidak hilang.
    pub fn load(&self) -> Result<Snippets, SnippetError> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Snippets::default()),
            Err(error) => return Err(SnippetError::Read(error)),
        };
        match parse(&bytes) {
            Ok(snippets) => Ok(snippets),
            Err(_) => {
                fs::rename(&self.path, self.path.with_extension("json.rusak"))
                    .map_err(SnippetError::Read)?;
                Ok(Snippets::default())
            }
        }
    }

    /// Mengubah isinya lalu menyimpan. Kalau `change` gagal, tidak ada yang ditulis.
    pub fn update<T>(
        &self,
        change: impl FnOnce(&mut Snippets) -> Result<T, SnippetError>,
    ) -> Result<(Snippets, T), SnippetError> {
        let _guard = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut snippets = self.load()?;
        let result = change(&mut snippets)?;
        write_atomic(&self.path, &snippets.to_file()).map_err(SnippetError::Write)?;
        Ok((snippets, result))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next_id() -> Uuid {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Uuid::from_u128(
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                .into(),
        )
    }

    fn snippet(title: &str, command: &str) -> Snippet {
        Snippet {
            id: next_id(),
            title: title.to_owned(),
            command: command.to_owned(),
            enter: false,
            category: String::new(),
            favorite: false,
            dangerous: false,
            scope: Scope::All,
            variables: BTreeMap::new(),
        }
    }

    fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    fn store() -> (tempfile::TempDir, SnippetStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = SnippetStore::new(dir.path().join("snippets.json"));
        (dir, store)
    }

    fn titles(snippets: &Snippets) -> Vec<&str> {
        snippets.snippets.iter().map(|s| s.title.as_str()).collect()
    }

    // --- Snippet ---

    #[test]
    fn baris_baru_di_akhir_berarti_langsung_dijalankan() {
        let run = snippet("bersih", "clear\n").checked().unwrap();
        assert_eq!(run.command, "clear");
        assert!(run.enter);
        assert_eq!(run.command_with_enter(), "clear\n");

        let paste = snippet("disk", "  df -h  ").checked().unwrap();
        assert_eq!(paste.command, "df -h");
        assert!(
            !paste.enter,
            "tanpa baris baru di akhir: menunggu Enter dari user"
        );
    }

    #[test]
    fn boleh_beberapa_baris_tapi_tanpa_karakter_kontrol_lain() {
        let multi = snippet(
            "x",
            "sudo systemctl stop nginx\r\nsudo systemctl start nginx",
        );
        let multi = multi.checked().unwrap();
        assert_eq!(
            multi.command,
            "sudo systemctl stop nginx\nsudo systemctl start nginx"
        );
        for bad in ["printf '\u{1b}[2J'", "tab\there", "a\u{85}b", "echo\u{7}"] {
            assert!(snippet("x", bad).checked().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn judul_dan_perintah_wajib_diisi() {
        assert!(snippet(" ", "ls").checked().is_err());
        assert!(snippet("ls", "  \n ").checked().is_err());
        assert!(snippet(&"x".repeat(MAX_TITLE + 1), "ls").checked().is_err());
        assert!(snippet("a\nb", "ls").checked().is_err());
    }

    #[test]
    fn berbahaya_karena_ditandai_atau_pola_perintah() {
        let rm = snippet("x", "sudo rm -rf /var/cache/nginx/*");
        assert_eq!(rm.danger(), Some(Danger::Pattern("rm -rf")));
        assert_eq!(snippet("x", "df -h").danger(), None);
        let marked = Snippet {
            dangerous: true,
            ..snippet("x", "./deploy.sh")
        };
        assert_eq!(marked.danger(), Some(Danger::Marked));
    }

    #[test]
    fn default_variabel_yang_tidak_valid_dibuang() {
        let s = Snippet {
            variables: values(&[("lines", "50"), ("9bad", "x"), ("file", "a\nb")]),
            ..snippet("x", "tail -n ${lines} ${file}")
        };
        let s = s.checked().unwrap();
        assert_eq!(s.variables, values(&[("lines", "50")]));
        assert_eq!(s.variable_names(), ["lines", "file"]);
    }

    #[test]
    fn cakupan_semua_grup_dan_host() {
        assert!(Scope::All.applies_to("web", ""));
        let db = Scope::Group {
            path: " Prod / DB ".to_owned(),
        };
        let db = db.checked().unwrap();
        assert_eq!(
            db,
            Scope::Group {
                path: "Prod/DB".to_owned()
            }
        );
        assert!(db.applies_to("x", "Prod/DB"));
        assert!(db.applies_to("x", "Prod/DB/Replica"));
        assert!(!db.applies_to("x", "Prod"));
        assert!(
            !db.applies_to("x", "Prod/DBX"),
            "bukan subgrup, hanya awalan nama yang sama"
        );
        let gateway = Scope::Host {
            name: "gateway".to_owned(),
        };
        assert!(gateway.applies_to("Gateway", "Prod"));
        assert!(!gateway.applies_to("gateway-2", "Prod"));
        let empty = Scope::Group {
            path: " / ".to_owned(),
        };
        assert!(empty.checked().is_err());
    }

    // --- pola berbahaya ---

    #[test]
    fn pola_berbahaya_terdeteksi() {
        let cases = [
            ("sudo rm -rf /var/cache/nginx/*", "rm -rf"),
            ("rm -fr build", "rm -rf"),
            ("rm  -Rvf x", "rm -rf"), // `-R` sama dengan `-r`; versi Java melewatkannya
            ("dd if=/dev/zero of=/dev/sda", "dd"),
            ("sudo mkfs.ext4 /dev/sdb1", "mkfs"),
            ("sudo reboot", "shutdown / reboot"),
            ("shutdown -h now", "shutdown / reboot"),
            ("chmod -R 777 /var/www", "chmod -R 777"),
            ("psql -c \"drop database app_dev;\"", "DROP"),
            ("DROP TABLE users", "DROP"),
            ("truncate  table logs", "TRUNCATE"),
        ];
        for (command, label) in cases {
            assert_eq!(detect_danger(command), Some(label), "{command}");
        }
    }

    #[test]
    fn perintah_biasa_tidak_terdeteksi() {
        let safe = [
            "rm file.txt",
            "df -h",
            "systemctl status nginx",
            "echo dropdown",
            "ls -rf",
            "farm -rf",
            "rebooting.log",
            "drop tables",
            "chmod 777 x",
        ];
        for command in safe {
            assert_eq!(detect_danger(command), None, "{command}");
        }
    }

    // --- variabel ---

    #[test]
    fn nama_variabel_urut_kemunculan_tanpa_duplikat() {
        let command = "journalctl -u ${service} -n ${lines} # ${service} $HOME ${9x} ${a-b}";
        assert_eq!(variable_names(command), ["service", "lines"]);
    }

    #[test]
    fn resolve_mengisi_yang_valid_saja() {
        let command = "journalctl -u ${service} -n ${lines}";
        let filled = values(&[("service", "nginx"), ("lines", "50")]);
        assert_eq!(resolve(command, &filled), "journalctl -u nginx -n 50");
        let blank = values(&[("service", "nginx"), ("lines", " ")]);
        assert_eq!(resolve(command, &blank), "journalctl -u nginx -n ${lines}");
        assert_eq!(missing_variables(command, &blank), ["lines"]);
        assert_eq!(
            resolve("echo ${a}", &values(&[("a", "$1 \\ ${a}")])),
            "echo $1 \\ ${a}"
        );
    }

    #[test]
    fn nilai_dengan_baris_baru_tidak_bisa_menyelipkan_enter() {
        let command = "systemctl status ${service}";
        let bad = values(&[("service", "nginx\nrm -rf /")]);
        assert_eq!(missing_variables(command, &bad), ["service"]);
        assert_eq!(resolve(command, &bad), command);
    }

    // --- yang dikirim ke shell ---

    #[test]
    fn satu_baris_tanpa_enter_hanya_teksnya() {
        assert_eq!(payload("df -h", false, true).unwrap(), "df -h");
        assert_eq!(payload("df -h", true, false).unwrap(), "df -h\r");
    }

    #[test]
    fn beberapa_baris_dibungkus_bracketed_paste_kalau_shell_memintanya() {
        assert_eq!(
            payload("a\nb", false, true).unwrap(),
            "\u{1b}[200~a\rb\u{1b}[201~"
        );
        assert_eq!(
            payload("a\nb", true, true).unwrap(),
            "\u{1b}[200~a\rb\u{1b}[201~\r"
        );
        assert_eq!(payload("a\nb", false, false).unwrap(), "a\rb");
    }

    #[test]
    fn tanpa_bracketed_paste_baris_awal_berjalan_lebih_dulu() {
        assert!(runs_early("a\nb", false, false));
        assert!(!runs_early("a\nb", false, true));
        assert!(!runs_early("a\nb", true, false), "memang diminta berjalan");
        assert!(!runs_early("a", false, false));
    }

    #[test]
    fn karakter_kontrol_ditolak_saat_dikirim() {
        assert!(payload("echo \u{1b}[201~; rm -rf /", false, true).is_err());
    }

    // --- penyimpanan ---

    #[test]
    fn file_belum_ada_berarti_kosong() {
        let (_dir, store) = store();
        assert_eq!(store.load().unwrap(), Snippets::default());
    }

    #[test]
    fn snippet_baru_di_depan_dan_diubah_di_tempatnya() {
        let (_dir, store) = store();
        let disk = snippet("disk", "df -h");
        let logs = snippet("Log nginx", "tail -f /var/log/nginx/error.log");
        store.update(|s| s.save(disk.clone())).unwrap();
        store.update(|s| s.save(logs.clone())).unwrap();
        let changed = Snippet {
            title: "Disk".to_owned(),
            command: "df -hT\n".to_owned(),
            favorite: true,
            ..disk.clone()
        };
        store.update(|s| s.save(changed)).unwrap();

        let loaded = store.load().unwrap();
        assert_eq!(titles(&loaded), ["Log nginx", "Disk"]);
        assert_eq!(loaded.snippets[1].command, "df -hT");
        assert!(loaded.snippets[1].enter);
        assert!(loaded.snippets[1].favorite);

        store
            .update(|s| {
                s.delete(logs.id);
                Ok(())
            })
            .unwrap();
        assert_eq!(titles(&store.load().unwrap()), ["Disk"]);
    }

    #[test]
    fn semua_field_tersimpan_dalam_format_version_2() {
        let (dir, store) = store();
        let (_, sistem) = store.update(|s| s.add_category("Sistem")).unwrap();
        let logs = Snippet {
            category: sistem.id.clone(),
            dangerous: true,
            scope: Scope::Group {
                path: "Prod/DB".to_owned(),
            },
            variables: values(&[("service", "app.service")]),
            ..snippet("Service logs", "journalctl -u ${service} -n ${lines}")
        };
        let gateway = Snippet {
            scope: Scope::Host {
                name: "gateway".to_owned(),
            },
            ..snippet("Koneksi gateway", "ss -tan | wc -l\n")
        };
        store.update(|s| s.save(logs.clone())).unwrap();
        store.update(|s| s.save(gateway.clone())).unwrap();

        let json = fs::read_to_string(dir.path().join("snippets.json")).unwrap();
        for part in [
            "\"version\": 2",
            "\"appliesTo\"",
            "\"folders\": [\n",
            "\"hosts\": [\n",
            "\"command\": \"ss -tan | wc -l\\n\"",
            "\"dangerous\": true",
        ] {
            assert!(json.contains(part), "{part} tidak ada di\n{json}");
        }
        let loaded = store.load().unwrap();
        let gateway = gateway.checked().unwrap();
        assert_eq!(loaded.snippets, [gateway.clone(), logs.checked().unwrap()]);
        assert_eq!(
            loaded.categories,
            [Category {
                id: "sistem".to_owned(),
                name: "Sistem".to_owned()
            }]
        );
        let for_replica: Vec<_> = loaded
            .for_host("db1", "Prod/DB/Replica")
            .map(|s| &s.title)
            .collect();
        assert_eq!(for_replica, ["Service logs"]);
        let for_gateway: Vec<_> = loaded.for_host("gateway", "").map(|s| &s.title).collect();
        assert_eq!(for_gateway, ["Koneksi gateway"]);
    }

    #[test]
    fn file_ekspor_dari_mobile_terbaca() {
        let file = br#"{"version":2,
            "categories":[{"id":"nginx","name":"Nginx"}],
            "snippets":[
              {"id":"5b1e0c3a-2f7d-4c61-9a8e-0d4b6f2a91c7","title":"Reload Nginx",
               "command":"sudo nginx -t && sudo systemctl reload nginx","category":"nginx","favorite":true},
              {"id":"88c2f847-f6d3-4406-8d44-1f12d735b700","title":"Clear screen","command":"clear\n",
               "unknownField":1}
            ]}"#;
        let loaded = parse(file).unwrap();
        assert_eq!(titles(&loaded), ["Reload Nginx", "Clear screen"]);
        assert!(loaded.snippets[0].favorite);
        assert_eq!(loaded.snippets[0].category, "nginx");
        assert!(loaded.snippets[1].enter);
    }

    /// Bentuk yang ditulis Jackson di versi Java: daftar yang tidak dipakai menjadi `null`.
    #[test]
    fn null_dari_versi_java_terbaca() {
        let file = br#"{
          "version" : 2,
          "categories" : [ { "id" : "web", "name" : "Web" } ],
          "snippets" : [ {
            "id" : "5b1e0c3a-2f7d-4c61-9a8e-0d4b6f2a91c7",
            "title" : "Uptime gateway",
            "command" : "uptime",
            "category" : "web",
            "favorite" : false,
            "appliesTo" : { "hosts" : [ "gateway" ], "folders" : null }
          }, {
            "id" : "88c2f847-f6d3-4406-8d44-1f12d735b700",
            "title" : "Log DB",
            "command" : "tail -f db.log",
            "favorite" : null,
            "appliesTo" : { "hosts" : null, "folders" : [ "Prod/DB" ] }
          } ],
          "remembered" : null
        }"#;
        let loaded = parse(file).unwrap();
        assert_eq!(
            loaded.snippets[0].scope,
            Scope::Host {
                name: "gateway".to_owned()
            }
        );
        assert_eq!(
            loaded.snippets[1].scope,
            Scope::Group {
                path: "Prod/DB".to_owned()
            }
        );
        assert!(!loaded.snippets[1].favorite);
    }

    #[test]
    fn format_lama_dimigrasikan() {
        let (dir, store) = store();
        let path = dir.path().join("snippets.json");
        fs::write(
            &path,
            r#"{"format":1,"snippets":[
              {"id":"6f1c9a52-3c8e-4a7e-9d43-0d2b1c3f4a11","name":"Vacuum","command":"vacuumdb --all","group":"Prod/DB"},
              {"id":"7a2d0b63-4d9f-4b8f-8e54-1e3c2d4f5b22","name":"disk","command":"df -h","group":""}
            ]}"#,
        )
        .unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(titles(&loaded), ["disk", "Vacuum"]);
        assert_eq!(
            loaded.snippets[1].scope,
            Scope::Group {
                path: "Prod/DB".to_owned()
            }
        );
        assert_eq!(loaded.snippets[0].scope, Scope::All);
        assert!(loaded.snippets.iter().all(|s| !s.enter));

        let first = loaded.snippets[0].id;
        store.update(|s| s.set_favorite(first, true)).unwrap();
        let json = fs::read_to_string(&path).unwrap();
        assert!(json.contains("\"version\": 2") && !json.contains("\"format\""));
        assert!(store.load().unwrap().snippets[0].favorite);
    }

    #[test]
    fn nilai_variabel_diingat_per_host() {
        let (_dir, store) = store();
        let logs = snippet("Logs", "journalctl -u ${service}");
        store.update(|s| s.save(logs.clone())).unwrap();
        let typed = values(&[("service", "nginx"), ("bad", "x"), ("lain", "a\nb")]);
        let (_, changed) = store
            .update(|s| Ok(s.remember("host-a", logs.id, &typed)))
            .unwrap();
        assert!(changed);

        let loaded = store.load().unwrap();
        assert_eq!(
            loaded.remembered("host-a", logs.id),
            values(&[("service", "nginx")])
        );
        assert!(loaded.remembered("host-b", logs.id).is_empty());

        store
            .update(|s| {
                s.delete(logs.id);
                Ok(())
            })
            .unwrap();
        let loaded = store.load().unwrap();
        assert!(
            loaded.remembered("host-a", logs.id).is_empty(),
            "ikut terhapus bersama snippet"
        );
        assert!(loaded.remembered.is_empty());
    }

    #[test]
    fn id_kategori_unik() {
        let mut snippets = Snippets::default();
        let a = snippets.add_category("Docker / K8s").unwrap();
        let b = snippets.add_category("docker k8s-baru").unwrap();
        assert_eq!(a.id, "docker-k8s");
        assert_eq!(b.id, "docker-k8s-baru");
        snippets.categories[1].name = "Lain".to_owned();
        let c = snippets.add_category("docker k8s").unwrap();
        assert_eq!(c.id, "docker-k8s-2");
        assert_eq!(snippets.add_category("!!!").unwrap().id, "kategori");
    }

    #[test]
    fn file_rusak_disisihkan_tidak_hilang() {
        let (dir, store) = store();
        fs::write(dir.path().join("snippets.json"), "{ ini bukan json").unwrap();
        assert_eq!(store.load().unwrap(), Snippets::default());
        assert!(dir.path().join("snippets.json.rusak").exists());
        store.update(|s| s.save(snippet("Disk", "df -h"))).unwrap();
        assert_eq!(store.load().unwrap().snippets.len(), 1);
    }

    #[test]
    fn snippet_tidak_valid_di_file_membuat_file_disisihkan() {
        let (dir, store) = store();
        fs::write(
            dir.path().join("snippets.json"),
            r#"{"version":2,"snippets":[{"id":"6f1c9a52-3c8e-4a7e-9d43-0d2b1c3f4a11","title":"x","command":"printf '\u001b[2J'"}]}"#,
        )
        .unwrap();
        assert!(store.load().unwrap().snippets.is_empty());
        assert!(dir.path().join("snippets.json.rusak").exists());
    }

    // --- kelola kategori, urutan, ekspor, impor ---

    #[test]
    fn nama_kategori_divalidasi() {
        let mut snippets = Snippets::default();
        snippets.add_category("Docker").unwrap();
        snippets.add_category("Nginx").unwrap();
        let problem = |name: &str, own: Option<&str>| {
            snippets.category_problem(name, own).map(|e| e.to_string())
        };
        let message = |error: SnippetError| Some(error.to_string());
        assert_eq!(problem("  ", None), message(SnippetError::CategoryMissing));
        assert_eq!(
            problem(&"x".repeat(25), None),
            message(SnippetError::CategoryTooLong)
        );
        assert_eq!(problem("nginx", None), message(SnippetError::CategoryTaken));
        assert_eq!(problem("NGINX", Some("nginx")), None, "nama sendiri boleh");
        assert_eq!(
            problem("Nginx", Some("docker")),
            message(SnippetError::CategoryTaken)
        );
        assert_eq!(problem("Redis", None), None);
    }

    #[test]
    fn tambah_ganti_nama_geser_hapus_kategori() {
        let (_dir, store) = store();
        let (_, docker) = store.update(|s| s.add_category("Docker")).unwrap();
        let (_, nginx) = store.update(|s| s.add_category("Nginx")).unwrap();
        let (_, db) = store.update(|s| s.add_category("Database")).unwrap();
        for title in ["ps", "logs"] {
            let item = Snippet {
                category: docker.id.clone(),
                ..snippet(title, "docker ps")
            };
            store.update(|s| s.save(item)).unwrap();
        }
        store
            .update(|s| s.rename_category(&docker.id, "Kontainer"))
            .unwrap();
        store
            .update(|s| {
                s.move_category(&db.id, -1);
                Ok(())
            })
            .unwrap();
        store
            .update(|s| {
                s.move_category(&db.id, -5);
                Ok(())
            })
            .unwrap();
        let names: Vec<_> = store
            .load()
            .unwrap()
            .categories
            .into_iter()
            .map(|c| c.name)
            .collect();
        assert_eq!(names, ["Kontainer", "Database", "Nginx"]);
        assert_eq!(store.load().unwrap().categories[0].id, "docker", "id tetap");

        let (after, moved) = store.update(|s| Ok(s.delete_category(&docker.id))).unwrap();
        assert_eq!(moved, 2);
        let ids: Vec<_> = after.categories.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, [db.id.as_str(), nginx.id.as_str()]);
        assert_eq!(after.snippets.len(), 2, "snippet tidak ikut terhapus");
        assert!(after.snippets.iter().all(|s| s.category.is_empty()));

        assert!(store.update(|s| s.add_category("nginx")).is_err());
        assert_eq!(store.load().unwrap().categories.len(), 2);
    }

    #[test]
    fn kategori_yang_tidak_ada_tidak_dipakai_snippet() {
        let mut snippets = Snippets::default();
        let saved = Snippet {
            category: "hilang".to_owned(),
            ..snippet("x", "ls")
        };
        assert_eq!(snippets.save(saved).unwrap().category, "");
    }

    #[test]
    fn urutan_manual_tersimpan() {
        let (_dir, store) = store();
        let a = snippet("a", "echo a");
        for item in [a.clone(), snippet("b", "echo b"), snippet("c", "echo c")] {
            store.update(|s| s.save(item)).unwrap();
        }
        store
            .update(|s| {
                s.move_snippet(a.id, 0);
                Ok(())
            })
            .unwrap();
        assert_eq!(titles(&store.load().unwrap()), ["a", "c", "b"]);
        store
            .update(|s| {
                s.move_snippet(a.id, 99);
                Ok(())
            })
            .unwrap();
        assert_eq!(titles(&store.load().unwrap()), ["c", "b", "a"]);
    }

    #[test]
    fn ekspor_dengan_atau_tanpa_extras() {
        let mut snippets = Snippets::default();
        let docker = snippets.add_category("Docker").unwrap();
        snippets.add_category("Nginx").unwrap();
        let logs = Snippet {
            category: docker.id,
            favorite: true,
            dangerous: true,
            scope: Scope::Group {
                path: "Production".to_owned(),
            },
            variables: values(&[("c", "web")]),
            ..snippet("Logs", "docker logs ${c}")
        };
        let logs = snippets.save(logs).unwrap();
        snippets.remember("host-1", logs.id, &values(&[("c", "nilai-host")]));

        let full = String::from_utf8(snippets.export(&[logs.id], true, true)).unwrap();
        for part in [
            "\"version\": 2",
            "\"name\": \"Nginx\"",
            "\"appliesTo\"",
            "\"dangerous\": true",
            "\"variables\"",
            "\"favorite\": true",
        ] {
            assert!(full.contains(part), "{part}");
        }
        assert!(!full.contains("remembered") && !full.contains("nilai-host"));

        let plain = String::from_utf8(snippets.export(&[logs.id], false, false)).unwrap();
        assert!(
            plain.contains("\"category\": \"docker\"") && plain.contains("\"name\": \"Docker\"")
        );
        for part in ["Nginx", "appliesTo", "dangerous", "variables"] {
            assert!(!plain.contains(part), "{part}");
        }
        let back = parse(&plain.into_bytes()).unwrap();
        assert_eq!(back.snippets[0].command, "docker logs ${c}");
    }

    #[test]
    fn impor_menambah_yang_belum_ada_tanpa_menimpa() {
        let mut mine = Snippets::default();
        let kept = mine.save(snippet("Punyaku", "uptime")).unwrap();
        let mut theirs = Snippets::default();
        let nginx = theirs.add_category("Nginx").unwrap();
        theirs.categories.push(Category {
            id: "kosong".to_owned(),
            name: "Kosong".to_owned(),
        });
        let changed = Snippet {
            title: "Diubah di sana".to_owned(),
            ..kept.clone()
        };
        theirs.save(changed).unwrap();
        let reload = Snippet {
            category: nginx.id,
            ..snippet("Reload", "sudo systemctl reload nginx")
        };
        let reload = theirs.save(reload).unwrap();
        let logs = theirs.save(snippet("Logs", "journalctl -u ${s}")).unwrap();
        theirs.remember("host-a", logs.id, &values(&[("s", "nginx")]));

        let report = mine.merge(&theirs.to_file()).unwrap();
        assert_eq!(
            report,
            ImportReport {
                added: 2,
                existing: 1,
                categories_added: 2
            }
        );
        assert_eq!(titles(&mine), ["Punyaku", "Logs", "Reload"]);
        assert_eq!(mine.find(reload.id).unwrap().category, "nginx");
        assert_eq!(
            mine.remembered("host-a", logs.id),
            values(&[("s", "nginx")])
        );

        let again = mine.merge(&theirs.to_file()).unwrap();
        assert_eq!(again.added, 0);
        assert_eq!(again.existing, 3);
    }

    #[test]
    fn impor_yang_tidak_valid_tidak_mengubah_apa_pun() {
        let mut mine = Snippets::default();
        mine.save(snippet("Punyaku", "uptime")).unwrap();
        let before = mine.clone();
        assert!(mine.merge(b"bukan json").is_err());
        assert!(mine.merge(br#"{"profiles":[]}"#).is_err());
        let bad = br#"{"version":2,"snippets":[
            {"id":"6f1c9a52-3c8e-4a7e-9d43-0d2b1c3f4a11","title":"ok","command":"ls"},
            {"id":"7a2d0b63-4d9f-4b8f-8e54-1e3c2d4f5b22","title":"x","command":"tab\there"}]}"#;
        assert!(mine.merge(bad).is_err());
        assert_eq!(mine, before);
    }
}
