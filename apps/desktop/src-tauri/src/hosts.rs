//! Daftar host, impor dari versi Java atau file, dan ekspor ke file.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use tauri::{State, WebviewWindow};
use termul_core::AppPaths;
use termul_core::files::write_atomic;
use termul_core::profile::{
    Change, HostProfile, ImportReport, ProfileError, ProfileStore, Profiles, Protocol, UserProfile,
};
use termul_ssh::KnownHosts;
use tokio::task::spawn_blocking;
use uuid::Uuid;

use crate::prompts::NativePrompter;
use crate::vault::Vault;

/// Jauh di atas daftar host mana pun, supaya file yang salah pilih tidak dimuat seluruhnya.
const MAX_IMPORT: u64 = 16 * 1024 * 1024;

#[derive(Clone)]
pub struct Hosts {
    profiles: Arc<ProfileStore>,
    known_hosts: Arc<KnownHosts>,
    java_dir: PathBuf,
}

impl Hosts {
    pub fn new(
        paths: &AppPaths,
        profiles: Arc<ProfileStore>,
        known_hosts: Arc<KnownHosts>,
    ) -> Self {
        Self {
            profiles,
            known_hosts,
            java_dir: paths.java_config_dir().to_owned(),
        }
    }

    /// Isi file Ekspor dan jumlah host di dalamnya.
    fn export(&self, ids: &[Uuid]) -> Result<(Vec<u8>, usize), String> {
        let profiles = self.profiles.load().map_err(message)?;
        let file = profiles.export(ids).map_err(message)?;
        let unique: HashSet<_> = ids.iter().collect();
        let count = unique
            .into_iter()
            .filter(|id| profiles.find(**id).is_some())
            .count();
        Ok((file, count))
    }

    fn java_profiles(&self) -> PathBuf {
        self.java_dir.join("profiles.json")
    }

    /// Hanya daftar host. Host key dan password tidak pernah diambil dari file ini.
    fn import_file(&self, path: &Path) -> Result<FileImport, String> {
        let failed = |error: String| format!("File tidak diimpor. {error}");
        let read = |error: io::Error| failed(error.to_string());
        if fs::metadata(path).map_err(read)?.len() > MAX_IMPORT {
            return Err(failed(message(ProfileError::NotProfiles)));
        }
        let file = fs::read(path).map_err(read)?;
        let imported = self
            .profiles
            .update(|profiles| profiles.import_file(&file))
            .map_err(|error| failed(message(error)))?;
        let (profiles, hosts) = imported;
        log::info!(
            "Impor profil dari file: {} host baru, {} sudah ada, {} dilewati",
            hosts.added,
            hosts.existing,
            hosts.skipped.len()
        );
        Ok(FileImport {
            list: HostList::from(&profiles),
            hosts,
        })
    }

    fn import(&self) -> Result<ImportResult, String> {
        let source = self.java_profiles();
        let java = fs::read(&source).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => format!("Data versi Java tidak ada di {}", source.display()),
            _ => format!("Data versi Java gagal dibaca: {error}"),
        })?;
        // Dibaca sebelum menyimpan apa pun, supaya kegagalannya tidak menghasilkan impor setengah jadi.
        let known_hosts = match fs::read_to_string(self.java_dir.join("known_hosts")) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(format!("known_hosts versi Java gagal dibaca: {error}")),
        };
        let (profiles, hosts) = self
            .profiles
            .update(|profiles| profiles.import(&java))
            .map_err(|error| format!("Data versi Java gagal diimpor. {error}"))?;
        let keys = self.known_hosts.import(&known_hosts);
        let keys = keys.map_err(|error| format!("Host sudah diimpor, tetapi {error}"))?;
        log::info!(
            "Impor dari versi Java: {} host baru, {} sudah ada, {} dilewati; {} host key baru, {} dilewati",
            hosts.added,
            hosts.existing,
            hosts.skipped.len(),
            keys.added,
            keys.skipped
        );
        Ok(ImportResult {
            list: HostList::from(&profiles),
            hosts,
            keys_added: keys.added,
            keys_skipped: keys.skipped,
        })
    }
}

#[derive(Debug, Serialize)]
pub struct GroupView {
    name: String,
    hosts: Vec<HostView>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostView {
    #[serde(flatten)]
    profile: HostProfile,
    guarded: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    list: HostList,
    hosts: ImportReport,
    keys_added: usize,
    keys_skipped: usize,
}

#[derive(Debug, Serialize)]
pub struct Exported {
    path: String,
    count: usize,
}

#[derive(Debug, Serialize)]
pub struct FileImport {
    list: HostList,
    hosts: ImportReport,
}

/// Semua yang dibutuhkan UI untuk menampilkan host.
#[derive(Debug, Serialize)]
pub struct HostList {
    /// Termasuk grup yang kosong.
    groups: Vec<GroupView>,
    favorites: Vec<Uuid>,
    /// Yang terakhir dipakai di depan.
    recent: Vec<Uuid>,
    users: Vec<UserProfile>,
}

impl From<&Profiles> for HostList {
    fn from(profiles: &Profiles) -> Self {
        let host = |profile: HostProfile| HostView {
            guarded: profile.needs_guard(),
            profile,
        };
        let groups = profiles.grouped().into_iter().map(|group| GroupView {
            name: group.name,
            hosts: group.hosts.into_iter().map(host).collect(),
        });
        Self {
            groups: groups.collect(),
            favorites: profiles.favorites().to_vec(),
            recent: profiles.recent().to_vec(),
            users: profiles.users(),
        }
    }
}

fn message(error: ProfileError) -> String {
    error.to_string()
}

// `async`: command ini membaca dan menulis disk, jadi tidak boleh berjalan di thread UI.

#[tauri::command(async)]
pub fn host_list(hosts: State<'_, Hosts>) -> Result<HostList, String> {
    let profiles = hosts.profiles.load().map_err(message)?;
    Ok(HostList::from(&profiles))
}

#[tauri::command(async)]
pub fn host_change(hosts: State<'_, Hosts>, change: Change) -> Result<HostList, String> {
    let changed = hosts.profiles.update(|profiles| profiles.apply(change));
    Ok(HostList::from(&changed.map_err(message)?.0))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResult {
    list: HostList,
    /// Host atau profil user-nya tersimpan, tetapi password yang diisi bersamanya tidak.
    secrets_problem: Option<String>,
}

/// Tanpa `id` berarti host baru. `draft` menunjuk password yang sudah diisi di form host baru itu.
#[tauri::command]
pub async fn host_save(
    window: WebviewWindow,
    hosts: State<'_, Hosts>,
    vault: State<'_, Arc<Vault>>,
    prompter: State<'_, NativePrompter>,
    mut host: serde_json::Map<String, serde_json::Value>,
    draft: Option<Uuid>,
) -> Result<Option<SaveResult>, String> {
    // Password host yang sudah ada disimpan lewat `secret_store`.
    let draft = draft.filter(|_| !host.contains_key("id"));
    host.entry("id")
        .or_insert_with(|| Uuid::new_v4().to_string().into());
    let host: HostProfile = serde_json::from_value(host.into())
        .map_err(|error| format!("Isian tidak valid: {error}"))?;
    let (id, name) = (host.id, host.name.clone());
    if host.protocol == Protocol::Ftp {
        // Seperti versi Java: FTP tanpa enkripsi dikonfirmasi saat pertama dipilih.
        let profiles = Arc::clone(&hosts.profiles);
        let before = spawn_blocking(move || {
            profiles
                .load()
                .map(|profiles| profiles.find(id).map(|p| p.protocol))
        });
        let before = before
            .await
            .map_err(|_| "Daftar host gagal diproses")?
            .map_err(message)?;
        let dialogs = prompter.for_window(&window);
        if before != Some(Protocol::Ftp) && !dialogs.plain_ftp(&host.host).await {
            return Ok(None);
        }
    }
    let profiles = Arc::clone(&hosts.profiles);
    let saved = spawn_blocking(move || profiles.update(|profiles| profiles.save(host)));
    let saved = saved.await.map_err(|_| "Daftar host gagal diproses")?;
    let (profiles, _) = saved.map_err(message)?;

    // Setelah host tersimpan, supaya isian yang ditolak tidak meninggalkan password tanpa pemilik di vault.
    let secrets_problem = match draft {
        None => None,
        Some(draft) => {
            let dialogs = prompter.for_window(&window);
            let stored = store_draft(&vault, draft, id, &name, &dialogs).await;
            stored.map(|reason| {
                format!("Host tersimpan, tetapi password-nya tidak: {reason}. Isi lagi lewat Edit")
            })
        }
    };
    Ok(Some(SaveResult {
        list: HostList::from(&profiles),
        secrets_problem,
    }))
}

/// Memindahkan password yang diisi di form ke vault. Hasilnya alasan kalau tidak tersimpan.
async fn store_draft(
    vault: &Arc<Vault>,
    draft: Uuid,
    owner: Uuid,
    name: &str,
    dialogs: &NativePrompter,
) -> Option<String> {
    match vault.store_draft(draft, owner, name, dialogs).await {
        Ok(true) => None,
        Ok(false) => Some("vault tidak dibuka".to_owned()),
        Err(error) => Some(error.to_string()),
    }
}

/// Menambah atau mengubah profil user. Password yang diisi di form profil user baru menunggu dengan id user itu.
#[tauri::command]
pub async fn user_save(
    window: WebviewWindow,
    hosts: State<'_, Hosts>,
    vault: State<'_, Arc<Vault>>,
    prompter: State<'_, NativePrompter>,
    user: UserProfile,
) -> Result<SaveResult, String> {
    let (id, name) = (user.id, user.name.clone());
    let profiles = Arc::clone(&hosts.profiles);
    let saved = spawn_blocking(move || profiles.update(|profiles| profiles.save_user(user)));
    let saved = saved.await.map_err(|_| "Daftar host gagal diproses")?;
    let (profiles, ()) = saved.map_err(message)?;
    let dialogs = prompter.for_window(&window);
    let problem = store_draft(&vault, id, id, &name, &dialogs).await;
    Ok(SaveResult {
        list: HostList::from(&profiles),
        secrets_problem: problem.map(|reason| {
            format!("Profil user tersimpan, tetapi password-nya tidak: {reason}. Isi lagi di sini")
        }),
    })
}

/// "Quick connect": profil sementara yang hanya ada selama tab-nya terbuka. Tidak masuk daftar host, file profil, atau
/// vault; password-nya ditanyakan lewat dialog native saat menyambung. FTP tanpa enkripsi dikonfirmasi setiap kali.
/// `None` kalau dibatalkan.
#[tauri::command]
pub async fn host_quick_connect(
    window: WebviewWindow,
    hosts: State<'_, Hosts>,
    prompter: State<'_, NativePrompter>,
    mut host: serde_json::Map<String, serde_json::Value>,
) -> Result<Option<HostView>, String> {
    host.insert("id".to_owned(), Uuid::new_v4().to_string().into());
    let host: HostProfile = serde_json::from_value(host.into())
        .map_err(|error| format!("Isian tidak valid: {error}"))?;
    if host.protocol == Protocol::Ftp && !prompter.for_window(&window).plain_ftp(&host.host).await {
        return Ok(None);
    }
    let profiles = Arc::clone(&hosts.profiles);
    let added = spawn_blocking(move || profiles.add_temporary(host));
    let added = added.await.map_err(|_| "Host gagal diproses")?;
    let profile = added.map_err(message)?;
    Ok(Some(HostView {
        guarded: profile.needs_guard(),
        profile,
    }))
}

/// Password host itu di vault ikut dihapus.
#[tauri::command]
pub async fn host_delete(
    hosts: State<'_, Hosts>,
    vault: State<'_, Arc<Vault>>,
    ids: Vec<Uuid>,
) -> Result<HostList, String> {
    let profiles = Arc::clone(&hosts.profiles);
    let deleting = ids.clone();
    let deleted = spawn_blocking(move || profiles.update(|profiles| profiles.delete(&deleting)));
    let deleted = deleted.await.map_err(|_| "Daftar host gagal diproses")?;
    let (profiles, _) = deleted.map_err(message)?;
    for id in ids {
        if let Err(error) = vault.forget_profile(id).await {
            log::warn!("Password host yang dihapus masih tertinggal di vault. {error}");
        }
    }
    Ok(HostList::from(&profiles))
}

/// Password profil user itu di vault ikut dihapus. Host yang memakainya tetap ada.
#[tauri::command]
pub async fn user_delete(
    hosts: State<'_, Hosts>,
    vault: State<'_, Arc<Vault>>,
    id: Uuid,
) -> Result<HostList, String> {
    let profiles = Arc::clone(&hosts.profiles);
    let deleted = spawn_blocking(move || {
        profiles.update(|profiles| {
            profiles.delete_user(id);
            Ok(())
        })
    });
    let deleted = deleted.await.map_err(|_| "Daftar host gagal diproses")?;
    let (profiles, ()) = deleted.map_err(message)?;
    if let Err(error) = vault.forget_profile(id).await {
        log::warn!("Password profil user yang dihapus masih tertinggal di vault. {error}");
    }
    Ok(HostList::from(&profiles))
}

/// User memilih file-nya di dialog native, jadi webview tidak bisa menunjuk file sendiri. `None` kalau dibatalkan.
#[tauri::command]
pub async fn host_import_file(
    window: WebviewWindow,
    hosts: State<'_, Hosts>,
    prompter: State<'_, NativePrompter>,
) -> Result<Option<FileImport>, String> {
    let Some(path) = prompter.for_window(&window).pick_profile_file().await else {
        return Ok(None);
    };
    let hosts = hosts.inner().clone();
    spawn_blocking(move || hosts.import_file(&path))
        .await
        .map_err(|_| "Daftar host gagal diproses")?
        .map(Some)
}

/// Isi file Ekspor untuk pratinjau dan Salin. Tidak berisi secret.
#[tauri::command(async)]
pub fn host_export_preview(hosts: State<'_, Hosts>, ids: Vec<Uuid>) -> Result<String, String> {
    let (file, _) = hosts.export(&ids)?;
    String::from_utf8(file).map_err(|_| "Isi ekspor gagal dibuat".to_owned())
}

/// Menyimpan file Ekspor ke lokasi yang dipilih user lewat dialog OS. `None` kalau dibatalkan.
#[tauri::command]
pub async fn host_export(
    window: WebviewWindow,
    hosts: State<'_, Hosts>,
    prompter: State<'_, NativePrompter>,
    ids: Vec<Uuid>,
) -> Result<Option<Exported>, String> {
    let hosts = hosts.inner().clone();
    // Dibuat sebelum dialog dibuka, supaya kegagalannya tidak muncul setelah user memilih lokasi.
    let (file, count) = spawn_blocking(move || hosts.export(&ids))
        .await
        .map_err(|_| "Daftar host gagal diproses")??;
    let name = format!("termul-profiles-{}.json", today());
    let Some(path) = prompter.for_window(&window).save_profile_file(name).await else {
        return Ok(None);
    };
    let written = path.clone();
    spawn_blocking(move || write_atomic(&written, &file))
        .await
        .map_err(|_| "File ekspor gagal ditulis")?
        .map_err(|error| format!("File ekspor gagal ditulis: {error}"))?;
    log::info!("Ekspor profil: {count} host");
    Ok(Some(Exported {
        path: path.display().to_string(),
        count,
    }))
}

/// Tanggal lokal untuk nama file, seperti versi Java.
pub fn today() -> String {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let date = now.date();
    format!(
        "{}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

/// Versi Java pernah dipakai di PC ini, jadi semua datanya bisa diimpor lewat [`host_import`].
#[tauri::command(async)]
pub fn host_java_found(hosts: State<'_, Hosts>) -> bool {
    hosts.java_profiles().is_file()
}

#[tauri::command(async)]
pub fn host_import(hosts: State<'_, Hosts>) -> Result<ImportResult, String> {
    hosts.import()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hosts(root: &Path) -> Hosts {
        let paths = AppPaths::under_root(root);
        let profiles = Arc::new(ProfileStore::new(paths.profiles_file()));
        let known_hosts = Arc::new(KnownHosts::new(paths.known_hosts_file()));
        Hosts::new(&paths, profiles, known_hosts)
    }

    #[test]
    fn impor_tidak_mengubah_folder_versi_java() {
        let dir = tempfile::tempdir().unwrap();
        let hosts = hosts(dir.path());
        let java = dir.path().join("java");
        fs::create_dir(&java).unwrap();
        let files = [
            (
                "profiles.json",
                r#"{"version":1,"profiles":[{"id":"00000000-0000-0000-0000-000000000001","name":"a","group":"G",
                    "host":"h","port":22,"username":"u","environment":"PROD"}]}"#,
            ),
            (
                "known_hosts",
                "h ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJdD7y3aLq454yWBdwLWbieU1ebz9/cu7/QEXn9OIeZJ\n",
            ),
        ];
        for (name, content) in files {
            fs::write(java.join(name), content).unwrap();
        }

        let result = hosts.import().unwrap();

        assert_eq!((result.hosts.added, result.keys_added), (1, 1));
        let json = serde_json::to_value(&result.list.groups).unwrap();
        assert_eq!(json[0]["hosts"][0]["guarded"], true);
        assert_eq!(json[0]["hosts"][0]["authMethod"], "AGENT");
        for (name, content) in files {
            assert_eq!(fs::read_to_string(java.join(name)).unwrap(), content);
        }
        assert_eq!(fs::read_dir(&java).unwrap().count(), files.len());
    }

    #[test]
    fn jumlah_ekspor_hanya_menghitung_host_yang_ada() {
        let dir = tempfile::tempdir().unwrap();
        let hosts = hosts(dir.path());
        let file = dir.path().join("ekspor.json");
        let content = r#"{"version":1,"profiles":[{"id":"00000000-0000-0000-0000-000000000001",
            "name":"a","host":"h","port":22,"username":"u"}]}"#;
        fs::write(&file, content).unwrap();
        hosts.import_file(&file).unwrap();
        let (a, missing) = (Uuid::from_u128(1), Uuid::from_u128(9));

        let (exported, count) = hosts.export(&[a, a, missing]).unwrap();

        assert_eq!(count, 1);
        let text = String::from_utf8(exported).unwrap();
        assert!(text.contains("\"profileOrder\"") && text.contains("\"snippets\": null"));
        assert!(hosts.export(&[missing]).is_err());
    }

    #[test]
    fn file_profil_hanya_mengisi_daftar_host() {
        let dir = tempfile::tempdir().unwrap();
        let hosts = hosts(&dir.path().join("data"));
        let file = dir.path().join("ekspor.json");
        let content = r#"{"version":1,"folders":["G"],"profiles":[{"id":"00000000-0000-0000-0000-000000000001",
            "name":"a","group":"G","host":"h","port":22,"username":"u"}]}"#;
        fs::write(&file, content).unwrap();

        assert_eq!(hosts.import_file(&file).unwrap().hosts.added, 1);

        assert_eq!(fs::read_to_string(&file).unwrap(), content);
        let written = fs::read_dir(dir.path().join("data/config")).unwrap();
        let names: Vec<_> = written.map(|entry| entry.unwrap().file_name()).collect();
        assert_eq!(names, ["profiles.json"]);
        fs::write(&file, "{}").unwrap();
        let error = hosts.import_file(&file).unwrap_err();
        assert_eq!(error, "File tidak diimpor. Bukan file profil TermUL");
    }

    #[test]
    fn tanpa_data_java_tidak_ada_yang_dibuat() {
        let dir = tempfile::tempdir().unwrap();

        assert!(hosts(dir.path()).import().is_err());

        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
