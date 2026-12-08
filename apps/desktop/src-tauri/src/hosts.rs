//! Daftar host dan impor dari versi Java.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use tauri::State;
use termul_core::AppPaths;
use termul_core::profile::{HostProfile, ImportReport, ProfileError, ProfileStore, Profiles};
use termul_ssh::KnownHosts;
use uuid::Uuid;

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

    fn import(&self) -> Result<ImportResult, String> {
        let source = self.java_dir.join("profiles.json");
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
            groups: view(&profiles),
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
struct HostView {
    #[serde(flatten)]
    profile: HostProfile,
    guarded: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    groups: Vec<GroupView>,
    hosts: ImportReport,
    keys_added: usize,
    keys_skipped: usize,
}

fn view(profiles: &Profiles) -> Vec<GroupView> {
    let groups = profiles.grouped().into_iter();
    groups
        .map(|group| GroupView {
            name: group.name.to_owned(),
            hosts: group
                .hosts
                .into_iter()
                .map(|profile| HostView {
                    guarded: profile.needs_guard(),
                    profile: profile.clone(),
                })
                .collect(),
        })
        .collect()
}

fn message(error: ProfileError) -> String {
    error.to_string()
}

// `async`: command ini membaca dan menulis disk, jadi tidak boleh berjalan di thread UI.

#[tauri::command(async)]
pub fn host_list(hosts: State<'_, Hosts>) -> Result<Vec<GroupView>, String> {
    let profiles = hosts.profiles.load().map_err(message)?;
    Ok(view(&profiles))
}

/// Tanpa `id` berarti host baru.
#[tauri::command(async)]
pub fn host_save(
    hosts: State<'_, Hosts>,
    mut host: serde_json::Map<String, serde_json::Value>,
) -> Result<Vec<GroupView>, String> {
    host.entry("id")
        .or_insert_with(|| Uuid::new_v4().to_string().into());
    let host: HostProfile = serde_json::from_value(host.into())
        .map_err(|error| format!("Isian tidak valid: {error}"))?;
    let saved = hosts.profiles.update(|profiles| profiles.save(host));
    Ok(view(&saved.map_err(message)?.0))
}

#[tauri::command(async)]
pub fn host_delete(hosts: State<'_, Hosts>, id: Uuid) -> Result<Vec<GroupView>, String> {
    let deleted = hosts.profiles.update(|profiles| profiles.delete(id));
    Ok(view(&deleted.map_err(message)?.0))
}

#[tauri::command(async)]
pub fn host_import(hosts: State<'_, Hosts>) -> Result<ImportResult, String> {
    hosts.import()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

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
        let json = serde_json::to_value(&result.groups).unwrap();
        assert_eq!(json[0]["hosts"][0]["guarded"], true);
        assert_eq!(json[0]["hosts"][0]["authMethod"], "AGENT");
        for (name, content) in files {
            assert_eq!(fs::read_to_string(java.join(name)).unwrap(), content);
        }
        assert_eq!(fs::read_dir(&java).unwrap().count(), files.len());
    }

    #[test]
    fn tanpa_data_java_tidak_ada_yang_dibuat() {
        let dir = tempfile::tempdir().unwrap();

        assert!(hosts(dir.path()).import().is_err());

        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
