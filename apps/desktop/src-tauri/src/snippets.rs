//! Snippet: daftar, kelola, impor/ekspor, dan mengirimnya ke terminal.
//!
//! Keputusan sebelum menempel ada di sini, bukan di UI: variabel wajib terisi, snippet berbahaya dan baris yang akan
//! langsung berjalan dikonfirmasi dulu, dan teks yang dikirim ke shell dibuat dan diperiksa di Rust.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{State, WebviewWindow};
use termul_core::AppPaths;
use termul_core::files::write_atomic;
use termul_core::profile::ProfileStore;
use termul_core::snippets::{
    self, Category, Danger, ImportReport, MAX_FILE, Snippet, SnippetError, SnippetStore, Snippets,
};
use tokio::task::spawn_blocking;
use uuid::Uuid;

use crate::prompts::NativePrompter;
use crate::ssh::Sessions;

#[derive(Clone)]
pub struct SnippetFiles {
    store: Arc<SnippetStore>,
    java_file: PathBuf,
}

impl SnippetFiles {
    pub fn new(paths: &AppPaths) -> Self {
        Self {
            store: Arc::new(SnippetStore::new(paths.snippets_file())),
            java_file: paths.java_config_dir().join("snippets.json"),
        }
    }

    fn load(&self) -> Result<Snippets, String> {
        self.store.load().map_err(message)
    }

    fn update<T>(
        &self,
        change: impl FnOnce(&mut Snippets) -> Result<T, SnippetError>,
    ) -> Result<(Snippets, T), String> {
        self.store.update(change).map_err(message)
    }

    /// File dari versi Java atau dari user. Kalau ada yang tidak valid, tidak ada yang diimpor.
    fn import(&self, path: &Path) -> Result<Imported, String> {
        let failed = |error: String| format!("Snippet tidak diimpor. {error}");
        let metadata = fs::metadata(path).map_err(|error| failed(error.to_string()))?;
        if metadata.len() > MAX_FILE {
            return Err(failed(message(SnippetError::NotSnippets)));
        }
        let file = fs::read(path).map_err(|error| failed(error.to_string()))?;
        let (snippets, report) = self
            .store
            .update(|snippets| snippets.merge(&file))
            .map_err(|error| failed(message(error)))?;
        log::info!(
            "Impor snippet: {} baru, {} sudah ada, {} kategori baru",
            report.added,
            report.existing,
            report.categories_added
        );
        Ok(Imported {
            list: SnippetList::from(&snippets),
            report,
        })
    }
}

fn message(error: SnippetError) -> String {
    error.to_string()
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetView {
    #[serde(flatten)]
    snippet: Snippet,
    danger: Option<Danger>,
    variable_names: Vec<String>,
}

impl From<&Snippet> for SnippetView {
    fn from(snippet: &Snippet) -> Self {
        Self {
            danger: snippet.danger(),
            variable_names: snippet.variable_names(),
            snippet: snippet.clone(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetList {
    snippets: Vec<SnippetView>,
    categories: Vec<Category>,
}

impl From<&Snippets> for SnippetList {
    fn from(snippets: &Snippets) -> Self {
        Self {
            snippets: snippets.snippets.iter().map(SnippetView::from).collect(),
            categories: snippets.categories.clone(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    list: SnippetList,
    report: ImportReport,
}

#[tauri::command(async)]
pub fn snippet_list(files: State<'_, SnippetFiles>) -> Result<SnippetList, String> {
    Ok(SnippetList::from(&files.load()?))
}

/// Menambah atau mengganti snippet; id baru dibuat UI.
#[tauri::command(async)]
pub fn snippet_save(
    files: State<'_, SnippetFiles>,
    snippet: Snippet,
) -> Result<SnippetList, String> {
    let (snippets, _) = files.update(|snippets| snippets.save(snippet))?;
    Ok(SnippetList::from(&snippets))
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SnippetChange {
    Delete { id: Uuid },
    Favorite { id: Uuid, favorite: bool },
    Move { id: Uuid, to: usize },
    AddCategory { name: String },
    RenameCategory { id: String, name: String },
    MoveCategory { id: String, delta: isize },
    DeleteCategory { id: String },
}

#[tauri::command(async)]
pub fn snippet_change(
    files: State<'_, SnippetFiles>,
    change: SnippetChange,
) -> Result<SnippetList, String> {
    let (snippets, ()) = files.update(|snippets| {
        match change {
            SnippetChange::Delete { id } => snippets.delete(id),
            SnippetChange::Favorite { id, favorite } => snippets.set_favorite(id, favorite)?,
            SnippetChange::Move { id, to } => snippets.move_snippet(id, to),
            SnippetChange::AddCategory { name } => {
                snippets.add_category(&name)?;
            }
            SnippetChange::RenameCategory { id, name } => snippets.rename_category(&id, &name)?,
            SnippetChange::MoveCategory { id, delta } => snippets.move_category(&id, delta),
            SnippetChange::DeleteCategory { id } => {
                snippets.delete_category(&id);
            }
        }
        Ok(())
    })?;
    Ok(SnippetList::from(&snippets))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabSnippet {
    #[serde(flatten)]
    view: SnippetView,
    /// Nilai awal variabel: yang terakhir dipakai di host ini, kalau belum ada nilai bawaan snippet.
    values: BTreeMap<String, String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabSnippets {
    host_name: String,
    snippets: Vec<TabSnippet>,
    categories: Vec<Category>,
}

/// Host di balik sebuah tab.
struct TabHost {
    /// Kunci nilai variabel yang diingat: id profil, atau `local` untuk terminal lokal.
    key: String,
    /// Untuk judul menu snippet.
    label: String,
    /// Nama dan grup untuk lingkup snippet. Kosong di terminal lokal, jadi di sana hanya snippet untuk semua host yang
    /// berlaku.
    name: String,
    group: String,
    /// Host sensitif: yang langsung berjalan dikonfirmasi dulu, sama seperti paste.
    guarded: bool,
}

fn tab_host(sessions: &Sessions, profiles: &ProfileStore, tab: u32) -> Result<TabHost, String> {
    let Some(id) = sessions.host_of(tab)? else {
        return Ok(TabHost {
            key: "local".to_owned(),
            label: "Terminal lokal".to_owned(),
            name: String::new(),
            group: String::new(),
            guarded: false,
        });
    };
    let profiles = profiles.load_with_temporary();
    let profiles = profiles.map_err(|error| error.to_string())?;
    let profile = profiles.find(id).ok_or("Host tab ini sudah tidak ada")?;
    Ok(TabHost {
        key: id.to_string(),
        label: profile.name.clone(),
        name: profile.name.clone(),
        group: profile.group.clone(),
        guarded: profile.needs_guard(),
    })
}

/// Snippet yang berlaku untuk host tab ini, urutan manual.
#[tauri::command(async)]
pub fn snippet_for_tab(
    files: State<'_, SnippetFiles>,
    sessions: State<'_, Sessions>,
    profiles: State<'_, Arc<ProfileStore>>,
    tab: u32,
) -> Result<TabSnippets, String> {
    let host = tab_host(&sessions, &profiles, tab)?;
    let snippets = files.load()?;
    let key = host.key;
    let for_host = snippets.for_host(&host.name, &host.group).map(|snippet| {
        let mut values = snippet.variables.clone();
        values.extend(snippets.remembered(&key, snippet.id));
        TabSnippet {
            view: SnippetView::from(snippet),
            values,
        }
    });
    Ok(TabSnippets {
        snippets: for_host.collect(),
        categories: snippets.categories.clone(),
        host_name: host.label,
    })
}

/// Yang perlu disetujui user sebelum snippet dipakai.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Confirm {
    danger: Option<Danger>,
    /// Baris awal langsung berjalan, karena shell tidak memakai bracketed paste.
    runs_early: bool,
    /// Host sensitif, dan snippet ini langsung berjalan.
    guarded: bool,
    /// Perintah dengan variabel yang sudah diisi.
    command: String,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Used {
    Confirm(Confirm),
    Sent,
    /// Teks untuk clipboard.
    Copied {
        text: String,
    },
}

/// Snippet dengan variabelnya yang sudah diisi. Gagal kalau masih ada variabel yang kosong.
fn resolved(
    snippets: &Snippets,
    id: Uuid,
    values: &BTreeMap<String, String>,
) -> Result<(Snippet, String), String> {
    let snippet = snippets.find(id).ok_or("Snippet sudah tidak ada")?;
    let missing = snippets::missing_variables(&snippet.command, values);
    if !missing.is_empty() {
        return Err(format!("Isi dulu: {}", missing.join(", ")));
    }
    Ok((snippet.clone(), snippets::resolve(&snippet.command, values)))
}

/// Menempel snippet ke terminal tab. Snippet berbahaya, dan beberapa baris di shell tanpa bracketed paste, baru dikirim
/// setelah `confirmed`.
#[tauri::command(async)]
#[expect(clippy::too_many_arguments, reason = "argumen command Tauri")]
pub fn snippet_send(
    files: State<'_, SnippetFiles>,
    sessions: State<'_, Sessions>,
    profiles: State<'_, Arc<ProfileStore>>,
    tab: u32,
    id: Uuid,
    values: BTreeMap<String, String>,
    bracketed_paste: bool,
    confirmed: bool,
) -> Result<Used, String> {
    let host = tab_host(&sessions, &profiles, tab)?;
    let snippets = files.load()?;
    let (snippet, command) = resolved(&snippets, id, &values)?;
    if !snippet.scope.applies_to(&host.name, &host.group) {
        return Err("Snippet ini tidak berlaku untuk host tab ini".to_owned());
    }
    let confirm = confirmation(&snippet, &command, bracketed_paste, host.guarded);
    if let Some(confirm) = confirm.filter(|_| !confirmed) {
        return Ok(Used::Confirm(confirm));
    }
    let payload = snippets::payload(&command, snippet.enter, bracketed_paste).map_err(message)?;
    sessions.type_text(tab, payload)?;
    log::info!("Snippet ditempel: {}", snippet.title);
    // Snippet sudah terkirim; gagal mengingat nilainya cukup dicatat.
    if let Err(error) = files.update(|snippets| Ok(snippets.remember(&host.key, id, &values))) {
        log::warn!("Nilai variabel snippet tidak tersimpan: {error}");
    }
    Ok(Used::Sent)
}

/// Yang perlu disetujui sebelum snippet ditempel, atau `None` kalau boleh langsung dikirim.
fn confirmation(
    snippet: &Snippet,
    command: &str,
    bracketed_paste: bool,
    guarded: bool,
) -> Option<Confirm> {
    let danger = snippet.danger();
    let runs_early = snippets::runs_early(command, snippet.enter, bracketed_paste);
    let guarded = guarded && (snippet.enter || runs_early);
    (danger.is_some() || runs_early || guarded).then(|| Confirm {
        danger,
        runs_early,
        guarded,
        command: command.to_owned(),
    })
}

/// Perintah dengan variabel yang sudah diisi, untuk disalin. Snippet berbahaya baru diberikan setelah `confirmed`.
#[tauri::command(async)]
pub fn snippet_copy(
    files: State<'_, SnippetFiles>,
    id: Uuid,
    values: BTreeMap<String, String>,
    confirmed: bool,
) -> Result<Used, String> {
    let snippets = files.load()?;
    let (snippet, command) = resolved(&snippets, id, &values)?;
    if let Some(danger) = snippet.danger().filter(|_| !confirmed) {
        return Ok(Used::Confirm(Confirm {
            danger: Some(danger),
            runs_early: false,
            guarded: false,
            command,
        }));
    }
    Ok(Used::Copied { text: command })
}

/// Versi Java pernah dipakai di PC ini dan punya snippet.
#[tauri::command(async)]
pub fn snippet_java_found(files: State<'_, SnippetFiles>) -> bool {
    files.java_file.is_file()
}

/// Snippet versi Java. File-nya hanya dibaca.
#[tauri::command(async)]
pub fn snippet_import_java(files: State<'_, SnippetFiles>) -> Result<Imported, String> {
    if !files.java_file.is_file() {
        return Err(format!(
            "Snippet versi Java tidak ada di {}",
            files.java_file.display()
        ));
    }
    files.import(&files.java_file)
}

/// User memilih file-nya di dialog native. `None` kalau dibatalkan.
#[tauri::command]
pub async fn snippet_import_file(
    window: WebviewWindow,
    files: State<'_, SnippetFiles>,
    prompter: State<'_, NativePrompter>,
) -> Result<Option<Imported>, String> {
    let Some(path) = prompter.for_window(&window).pick_snippet_file().await else {
        return Ok(None);
    };
    let files = files.inner().clone();
    spawn_blocking(move || files.import(&path))
        .await
        .map_err(|_| "Snippet gagal diproses")?
        .map(Some)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    ids: Vec<Uuid>,
    /// Cakupan host, tanda berbahaya, dan nilai bawaan variabel.
    extras: bool,
    all_categories: bool,
}

fn export(files: &SnippetFiles, options: &ExportOptions) -> Result<Vec<u8>, String> {
    let snippets = files.load()?;
    Ok(snippets.export(&options.ids, options.extras, options.all_categories))
}

/// Isi file ekspor untuk pratinjau dan Salin. Tidak berisi nilai variabel yang diingat per host.
#[tauri::command(async)]
pub fn snippet_export_preview(
    files: State<'_, SnippetFiles>,
    options: ExportOptions,
) -> Result<String, String> {
    String::from_utf8(export(&files, &options)?).map_err(|_| "Isi ekspor gagal dibuat".to_owned())
}

/// Menyimpan file ekspor ke lokasi yang dipilih user. Hasilnya path-nya, atau `None` kalau dibatalkan.
#[tauri::command]
pub async fn snippet_export(
    window: WebviewWindow,
    files: State<'_, SnippetFiles>,
    prompter: State<'_, NativePrompter>,
    options: ExportOptions,
) -> Result<Option<String>, String> {
    let source = files.inner().clone();
    let count = options.ids.len();
    let file = spawn_blocking(move || export(&source, &options))
        .await
        .map_err(|_| "Snippet gagal diproses")??;
    let name = format!("termul-snippets-{}.json", crate::hosts::today());
    let Some(path) = prompter.for_window(&window).save_snippet_file(name).await else {
        return Ok(None);
    };
    let written = path.clone();
    spawn_blocking(move || write_atomic(&written, &file))
        .await
        .map_err(|_| "File ekspor gagal ditulis")?
        .map_err(|error| format!("File ekspor gagal ditulis: {error}"))?;
    log::info!("Ekspor snippet: {count} snippet");
    Ok(Some(path.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snippet(command: &str) -> Snippet {
        Snippet {
            id: Uuid::from_u128(7),
            title: "Logs".to_owned(),
            command: command.to_owned(),
            enter: false,
            category: String::new(),
            favorite: false,
            dangerous: false,
            scope: snippets::Scope::All,
            variables: BTreeMap::new(),
        }
    }

    #[test]
    fn variabel_kosong_menahan_snippet() {
        let mut list = Snippets::default();
        let saved = list
            .save(snippet("journalctl -u ${service} -n ${lines}"))
            .unwrap();
        let some = BTreeMap::from([("service".to_owned(), "nginx".to_owned())]);
        let error = resolved(&list, saved.id, &some).unwrap_err();
        assert_eq!(error, "Isi dulu: lines");

        let all = BTreeMap::from([
            ("service".to_owned(), "nginx".to_owned()),
            ("lines".to_owned(), "50".to_owned()),
        ]);
        let (_, command) = resolved(&list, saved.id, &all).unwrap();
        assert_eq!(command, "journalctl -u nginx -n 50");
    }

    #[test]
    fn yang_perlu_dikonfirmasi_sebelum_ditempel() {
        let ask = |command: &str, enter: bool, bracketed: bool, guarded: bool| {
            let item = Snippet {
                enter,
                ..snippet(command)
            };
            confirmation(&item, command, bracketed, guarded)
                .map(|c| (c.danger.is_some(), c.runs_early, c.guarded))
        };
        assert_eq!(ask("df -h", true, true, false), None);
        assert_eq!(
            ask("df -h", false, false, true),
            None,
            "host sensitif, tapi menunggu Enter"
        );
        assert_eq!(ask("df -h", true, true, true), Some((false, false, true)));
        assert_eq!(
            ask("a\nb", false, true, true),
            None,
            "bracketed paste: menunggu Enter"
        );
        assert_eq!(ask("a\nb", false, false, false), Some((false, true, false)));
        assert_eq!(
            ask("sudo reboot", false, true, false),
            Some((true, false, false))
        );
    }

    #[test]
    fn file_impor_dibaca_tanpa_diubah() {
        let dir = tempfile::tempdir().unwrap();
        let files = SnippetFiles::new(&AppPaths::under_root(dir.path()));
        let source = dir.path().join("java").join("snippets.json");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        let java = br#"{"version":2,"snippets":[{"id":"5b1e0c3a-2f7d-4c61-9a8e-0d4b6f2a91c7","title":"Disk","command":"df -h"}]}"#;
        fs::write(&source, java).unwrap();

        let imported = files.import(&files.java_file.clone()).unwrap();
        assert_eq!(imported.report.added, 1);
        assert_eq!(fs::read(&source).unwrap(), java);
        assert_eq!(files.load().unwrap().snippets[0].title, "Disk");
    }
}
