//! Profil host (`profiles.json`), dengan field dan arti yang sama seperti versi Java. Tidak boleh berisi secret.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::files::write_atomic;

const VERSION: u32 = 1;
const MAX_JUMPS: usize = 4;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AuthMethod {
    Key,
    /// Key default di `~/.ssh`, lalu password.
    #[default]
    Agent,
    Password,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Environment {
    Prod,
    Staging,
    Dev,
    #[default]
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostProfile {
    pub id: Uuid,
    pub name: String,
    /// Path seperti `Produksi/Backend`; kosong berarti tanpa grup.
    #[serde(default, deserialize_with = "or_default")]
    pub group: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    #[serde(default, deserialize_with = "or_default")]
    pub auth_method: AuthMethod,
    #[serde(default)]
    pub private_key_path: Option<String>,
    #[serde(default)]
    pub jump_host_id: Option<Uuid>,
    #[serde(default, deserialize_with = "or_default")]
    pub environment: Environment,
    #[serde(default)]
    pub initial_directory: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    /// `None` berarti mengikuti environment.
    #[serde(default)]
    pub sensitive: Option<bool>,
    /// Field yang belum dipakai versi ini, misalnya `autoSudo`; dipertahankan saat disimpan.
    #[serde(flatten)]
    other: Map<String, Value>,
}

/// Versi Java menulis `null` untuk nilai kosong.
fn or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    #[error("{0} wajib diisi")]
    Missing(&'static str),
    #[error("{0} berisi spasi atau karakter yang tidak diizinkan")]
    InvalidText(&'static str),
    #[error("Port harus 1–65535")]
    InvalidPort,
    #[error("Jump host tidak ditemukan. Pilih ulang di pengaturan host")]
    JumpNotFound,
    #[error("Jump host berputar kembali ke host yang sama, atau rantainya terlalu panjang")]
    JumpLoop,
    #[error("Masih dipakai sebagai jump host oleh: {0}")]
    UsedAsJump(String),
    #[error("Host tidak ditemukan")]
    NotFound,
    #[error("Daftar host gagal dibaca: {0}")]
    Read(#[source] io::Error),
    #[error("Isi daftar host rusak: {0}")]
    Corrupt(String),
    #[error("Daftar host berasal dari versi aplikasi yang lebih baru")]
    NewerVersion,
    #[error("Daftar host gagal disimpan: {0}")]
    Write(#[source] io::Error),
}

impl HostProfile {
    /// Host yang perlu pengaman tambahan. Satu-satunya sumber keputusan itu; jangan memeriksa environment langsung.
    pub fn needs_guard(&self) -> bool {
        self.sensitive
            .unwrap_or(self.environment == Environment::Prod)
    }

    /// Merapikan isian dan menolak yang tidak bisa dipakai.
    fn normalized(mut self) -> Result<Self, ProfileError> {
        self.name = required(&self.name, "Nama")?;
        self.host = required(&self.host, "Alamat host")?;
        self.username = required(&self.username, "Username")?;
        self.group = normalize_group(&self.group);
        for text in [
            &mut self.private_key_path,
            &mut self.initial_directory,
            &mut self.notes,
        ] {
            *text = text
                .take()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty());
        }
        let spaced = |text: &str| text.contains(|c: char| c.is_whitespace() || c.is_control());
        if spaced(&self.host) {
            return Err(ProfileError::InvalidText("Alamat host"));
        }
        if spaced(&self.username) {
            return Err(ProfileError::InvalidText("Username"));
        }
        // Folder awal diketik ke shell, jadi baris baru di dalamnya akan menjalankan perintah lain.
        let directory = self.initial_directory.as_deref().unwrap_or_default();
        if directory.contains(char::is_control) {
            return Err(ProfileError::InvalidText("Folder awal"));
        }
        if self.port == 0 {
            return Err(ProfileError::InvalidPort);
        }
        if self.auth_method == AuthMethod::Key && self.private_key_path.is_none() {
            return Err(ProfileError::Missing("File private key"));
        }
        Ok(self)
    }

    fn is_ftp(&self) -> bool {
        let protocol = self.other.get("protocol").and_then(Value::as_str);
        protocol.is_some_and(|protocol| protocol != "SSH")
    }
}

fn required(text: &str, field: &'static str) -> Result<String, ProfileError> {
    match text.trim() {
        "" => Err(ProfileError::Missing(field)),
        text => Ok(text.to_owned()),
    }
}

/// Merapikan tiap bagian dan membuang yang kosong: ` a // b\c/ ` menjadi `a/b/c`.
fn normalize_group(group: &str) -> String {
    group
        .split(['/', '\\'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profiles {
    version: u32,
    /// Grup yang dibuat tersendiri, termasuk yang kosong.
    #[serde(default, deserialize_with = "or_default")]
    groups: BTreeSet<String>,
    #[serde(default, deserialize_with = "or_default")]
    profiles: Vec<HostProfile>,
    #[serde(default, deserialize_with = "or_default")]
    favorites: Vec<Uuid>,
    #[serde(default, deserialize_with = "or_default")]
    recent: Vec<Uuid>,
    #[serde(default, deserialize_with = "or_default")]
    group_order: Vec<String>,
    #[serde(default, deserialize_with = "or_default")]
    profile_order: Vec<Uuid>,
    /// Field dari versi aplikasi yang lebih baru; dipertahankan saat disimpan.
    #[serde(flatten)]
    other: Map<String, Value>,
}

impl Default for Profiles {
    fn default() -> Self {
        Self {
            version: VERSION,
            groups: BTreeSet::new(),
            profiles: Vec::new(),
            favorites: Vec::new(),
            recent: Vec::new(),
            group_order: Vec::new(),
            profile_order: Vec::new(),
            other: Map::new(),
        }
    }
}

/// Grup yang berisi host, sesuai urutan tampil.
#[derive(Debug, PartialEq)]
pub struct HostGroup<'a> {
    pub name: &'a str,
    pub hosts: Vec<&'a HostProfile>,
}

/// Hasil impor untuk ditampilkan ke user.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct ImportReport {
    pub added: usize,
    /// Sudah ada di aplikasi ini, dan tidak diubah.
    pub existing: usize,
    pub skipped: Vec<SkippedHost>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SkippedHost {
    pub name: String,
    pub reason: String,
}

impl Profiles {
    fn parse(bytes: &[u8]) -> Result<Self, ProfileError> {
        let profiles: Self = serde_json::from_slice(bytes)
            .map_err(|error| ProfileError::Corrupt(error.to_string()))?;
        if profiles.version > VERSION {
            return Err(ProfileError::NewerVersion);
        }
        let mut ids = HashSet::new();
        if !profiles.profiles.iter().all(|p| ids.insert(p.id)) {
            return Err(ProfileError::Corrupt("ada id yang sama".to_owned()));
        }
        Ok(profiles)
    }

    pub fn find(&self, id: Uuid) -> Option<&HostProfile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }

    /// Host itu sendiri, diikuti jump host-nya dari yang terdekat ke tujuan. Jump host yang hilang adalah error, bukan
    /// alasan untuk menyambung langsung.
    pub fn route(&self, id: Uuid) -> Result<Vec<&HostProfile>, ProfileError> {
        let mut route = vec![self.find(id).ok_or(ProfileError::NotFound)?];
        while let Some(next) = route.last().and_then(|profile| profile.jump_host_id) {
            if route.len() > MAX_JUMPS || route.iter().any(|profile| profile.id == next) {
                return Err(ProfileError::JumpLoop);
            }
            route.push(self.find(next).ok_or(ProfileError::JumpNotFound)?);
        }
        Ok(route)
    }

    /// Urutan grup dan host yang diatur user didahulukan, sisanya urut abjad.
    pub fn grouped(&self) -> Vec<HostGroup<'_>> {
        let mut names: Vec<&str> = self.profiles.iter().map(|p| p.group.as_str()).collect();
        names.sort_by(|a, b| self.compare_groups(a, b));
        names.dedup();
        names
            .into_iter()
            .map(|name| {
                let mut hosts: Vec<_> = self.profiles.iter().filter(|p| p.group == name).collect();
                hosts.sort_by_key(|p| (rank(&self.profile_order, &p.id), p.name.to_lowercase()));
                HostGroup { name, hosts }
            })
            .collect()
    }

    /// Dibandingkan per bagian path, sehingga induk selalu sebelum anaknya.
    fn compare_groups(&self, a: &str, b: &str) -> Ordering {
        let parts = |group: &str| {
            let mut path = String::new();
            let mut keys = Vec::new();
            for part in group.split('/').filter(|part| !part.is_empty()) {
                if !path.is_empty() {
                    path.push('/');
                }
                path.push_str(part);
                let order = rank(&self.group_order, &path);
                keys.push((order, part.to_lowercase(), part.to_owned()));
            }
            keys
        };
        parts(a).cmp(&parts(b))
    }

    /// Menambah, atau mengganti yang id-nya sama.
    pub fn save(&mut self, profile: HostProfile) -> Result<(), ProfileError> {
        let mut profile = profile.normalized()?;
        let id = profile.id;
        let mut changed = self.clone();
        // Field yang tidak dikenal hanya berasal dari file, bukan dari pemanggil.
        match changed.profiles.iter_mut().find(|p| p.id == id) {
            Some(existing) => {
                profile.other = std::mem::take(&mut existing.other);
                *existing = profile;
            }
            None => {
                profile.other = Map::new();
                changed.profiles.push(profile);
            }
        }
        changed.route(id)?;
        *self = changed;
        Ok(())
    }

    /// Ditolak selama masih dipakai sebagai jump host. Versi Java mengubah pemakainya menjadi koneksi langsung, yang
    /// bisa menyambung lewat jaringan yang tidak dimaksud user.
    pub fn delete(&mut self, id: Uuid) -> Result<(), ProfileError> {
        let users = self.profiles.iter().filter(|p| p.jump_host_id == Some(id));
        let users: Vec<_> = users.map(|p| p.name.as_str()).collect();
        if !users.is_empty() {
            return Err(ProfileError::UsedAsJump(users.join(", ")));
        }
        self.profiles.retain(|p| p.id != id);
        for ids in [
            &mut self.favorites,
            &mut self.recent,
            &mut self.profile_order,
        ] {
            ids.retain(|other| *other != id);
        }
        Ok(())
    }

    /// Menambahkan isi `profiles.json` versi Java. Host yang sudah ada di sini tidak diubah, jadi aman diulang.
    pub fn import(&mut self, java: &[u8]) -> Result<ImportReport, ProfileError> {
        let java = Self::parse(java)?;
        let mut report = ImportReport::default();
        for profile in java.profiles {
            if self.find(profile.id).is_some() {
                report.existing += 1;
                continue;
            }
            let name = profile.name.clone();
            let reason = if profile.is_ftp() {
                "FTP belum didukung".to_owned()
            } else {
                match profile.normalized() {
                    Ok(profile) => {
                        self.profiles.push(profile);
                        report.added += 1;
                        continue;
                    }
                    Err(error) => error.to_string(),
                }
            };
            report.skipped.push(SkippedHost { name, reason });
        }
        self.groups.extend(java.groups);
        append_new(&mut self.group_order, java.group_order);
        let ids: HashSet<_> = self.profiles.iter().map(|profile| profile.id).collect();
        for (ours, theirs) in [
            (&mut self.favorites, java.favorites),
            (&mut self.recent, java.recent),
            (&mut self.profile_order, java.profile_order),
        ] {
            append_new(ours, theirs);
            ours.retain(|id| ids.contains(id));
        }
        Ok(report)
    }
}

/// Posisi di urutan yang diatur user; yang tidak tercantum menyusul di belakang.
fn rank<T: PartialEq>(order: &[T], item: &T) -> usize {
    order.iter().position(|o| o == item).unwrap_or(usize::MAX)
}

fn append_new<T: PartialEq>(list: &mut Vec<T>, items: Vec<T>) {
    for item in items {
        if !list.contains(&item) {
            list.push(item);
        }
    }
}

#[derive(Debug)]
pub struct ProfileStore {
    path: PathBuf,
    writing: Mutex<()>,
}

impl ProfileStore {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            writing: Mutex::new(()),
        }
    }

    /// File yang belum ada berarti daftar kosong. File yang rusak adalah error dan tidak pernah ditimpa.
    pub fn load(&self) -> Result<Profiles, ProfileError> {
        match fs::read(&self.path) {
            Ok(bytes) => Profiles::parse(&bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Profiles::default()),
            Err(error) => Err(ProfileError::Read(error)),
        }
    }

    /// Membaca, mengubah, lalu menyimpan. Tidak ada yang tersimpan kalau `change` gagal.
    pub fn update<T>(
        &self,
        change: impl FnOnce(&mut Profiles) -> Result<T, ProfileError>,
    ) -> Result<(Profiles, T), ProfileError> {
        let _guard = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let before = self.load()?;
        let mut profiles = before.clone();
        let result = change(&mut profiles)?;
        if profiles != before {
            let bytes = serde_json::to_vec_pretty(&profiles)
                .map_err(|error| ProfileError::Write(error.into()))?;
            write_atomic(&self.path, &bytes).map_err(ProfileError::Write)?;
        }
        Ok((profiles, result))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(number: u128) -> Uuid {
        Uuid::from_u128(number)
    }

    fn profile(number: u128, name: &str, group: &str) -> HostProfile {
        serde_json::from_value(serde_json::json!({
            "id": id(number), "name": name, "group": group, "host": "h", "port": 22, "username": "u"
        }))
        .unwrap()
    }

    fn with(profiles: Vec<HostProfile>) -> Profiles {
        Profiles {
            profiles,
            ..Profiles::default()
        }
    }

    /// Bentuk yang ditulis versi Java, termasuk `null` dan field yang belum dipakai di sini.
    const JAVA: &str = r#"{
      "version": 1, "groups": ["Kosong", "Produksi"],
      "profiles": [
        {"id":"00000000-0000-0000-0000-000000000001","name":"db","group":"Produksi/Data","host":"db.contoh",
         "port":2222,"username":"dev","authMethod":"KEY","privateKeyPath":"C:\\keys\\id",
         "jumpHostId":"00000000-0000-0000-0000-000000000002","environment":"PROD","initialDirectory":"/srv",
         "notes":null,"autoSudo":true,"os":{"id":"debian"},"terminalTheme":null,"protocol":"SSH","sensitive":null},
        {"id":"00000000-0000-0000-0000-000000000002","name":"bastion","group":"","host":"b.contoh","port":22,
         "username":"dev","authMethod":"AGENT","privateKeyPath":null,"jumpHostId":null,"environment":"NONE"},
        {"id":"00000000-0000-0000-0000-000000000003","name":"arsip","group":"","host":"f.contoh","port":21,
         "username":"web","authMethod":"PASSWORD","protocol":"FTPS"}
      ],
      "favorites": ["00000000-0000-0000-0000-000000000003","00000000-0000-0000-0000-000000000001"],
      "recent": null, "groupOrder": ["Produksi"], "profileOrder": []
    }"#;

    #[test]
    fn impor_melewati_ftp_dan_mempertahankan_field_lain() {
        let mut profiles = Profiles::default();

        let report = profiles.import(JAVA.as_bytes()).unwrap();

        assert_eq!((report.added, report.existing), (2, 0));
        assert_eq!(report.skipped.len(), 1);
        assert_eq!(report.skipped[0].name, "arsip");
        assert_eq!(profiles.favorites, [id(1)]);
        let route = profiles.route(id(1)).unwrap();
        assert_eq!(route.len(), 2);
        assert_eq!(route[1].name, "bastion");
        assert!(route[0].needs_guard());
        assert_eq!(route[0].other["autoSudo"], true);
    }

    #[test]
    fn impor_ulang_tidak_mengubah_host_yang_sudah_ada() {
        let mut profiles = Profiles::default();
        profiles.import(JAVA.as_bytes()).unwrap();
        let mut edited = profiles.find(id(1)).unwrap().clone();
        edited.name = "db baru".to_owned();
        profiles.save(edited).unwrap();
        let before = profiles.clone();

        let report = profiles.import(JAVA.as_bytes()).unwrap();

        assert_eq!((report.added, report.existing), (0, 2));
        assert_eq!(profiles, before);
        assert_eq!(profiles.find(id(1)).unwrap().other["autoSudo"], true);
    }

    #[test]
    fn isian_dirapikan_dan_field_lain_tidak_bisa_diisi_dari_luar() {
        let mut profiles = Profiles::default();
        let mut input = profile(1, " web ", r" Produksi // Backend\api/ ");
        input.host = " srv ".to_owned();
        input.notes = Some("  ".to_owned());
        input.other.insert("autoSudo".to_owned(), true.into());

        profiles.save(input).unwrap();

        let saved = profiles.find(id(1)).unwrap();
        assert_eq!(saved.name, "web");
        assert_eq!(saved.group, "Produksi/Backend/api");
        assert_eq!(saved.host, "srv");
        assert_eq!(saved.notes, None);
        assert!(saved.other.is_empty());
    }

    #[test]
    fn isian_yang_tidak_bisa_dipakai_ditolak() {
        let changes: [fn(&mut HostProfile); 8] = [
            |p| p.name = " ".to_owned(),
            |p| p.host = "a b".to_owned(),
            |p| p.username = "u\u{1b}".to_owned(),
            |p| p.port = 0,
            |p| p.auth_method = AuthMethod::Key,
            |p| p.initial_directory = Some("/srv\nreboot".to_owned()),
            |p| p.jump_host_id = Some(p.id),
            |p| p.jump_host_id = Some(id(99)),
        ];
        for (index, change) in changes.iter().enumerate() {
            let mut profiles = Profiles::default();
            let mut input = profile(1, "a", "");
            change(&mut input);

            assert!(profiles.save(input).is_err(), "perubahan ke-{index}");
            assert_eq!(profiles, Profiles::default());
        }
    }

    #[test]
    fn jump_host_yang_berputar_ditolak() {
        let mut first = profile(1, "a", "");
        let mut second = profile(2, "b", "");
        second.jump_host_id = Some(id(1));
        let mut profiles = with(vec![first.clone(), second]);
        first.jump_host_id = Some(id(2));

        assert!(matches!(profiles.save(first), Err(ProfileError::JumpLoop)));
    }

    #[test]
    fn jump_host_yang_hilang_tidak_menjadi_koneksi_langsung() {
        let mut host = profile(1, "a", "");
        host.jump_host_id = Some(id(9));
        let profiles = with(vec![host]);

        let route = profiles.route(id(1));

        assert!(matches!(route, Err(ProfileError::JumpNotFound)));
    }

    #[test]
    fn host_yang_dipakai_sebagai_jump_tidak_bisa_dihapus() {
        let mut user = profile(2, "db", "");
        user.jump_host_id = Some(id(1));
        let mut profiles = with(vec![profile(1, "bastion", ""), user]);
        profiles.favorites = vec![id(2)];

        let refused = profiles.delete(id(1));
        assert!(matches!(refused, Err(ProfileError::UsedAsJump(names)) if names == "db"));

        profiles.delete(id(2)).unwrap();
        profiles.delete(id(1)).unwrap();
        assert_eq!(profiles, Profiles::default());
    }

    #[test]
    fn urutan_user_didahulukan_lalu_abjad_dan_induk_sebelum_anak() {
        let mut profiles = with(vec![
            profile(1, "b", "Zeta"),
            profile(2, "A", "Zeta"),
            profile(3, "c", "Zeta"),
            profile(4, "x", "alfa/Sub"),
            profile(5, "x", "Alfa Dua"),
            profile(6, "x", "alfa"),
            profile(7, "x", ""),
        ]);
        profiles.group_order = vec!["Zeta".to_owned()];
        profiles.profile_order = vec![id(3)];

        let groups = profiles.grouped();

        let names: Vec<_> = groups.iter().map(|group| group.name).collect();
        assert_eq!(names, ["", "Zeta", "alfa", "alfa/Sub", "Alfa Dua"]);
        let hosts: Vec<_> = groups[1].hosts.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(hosts, ["c", "A", "b"]);
    }

    #[test]
    fn sensitif_mengikuti_environment_kecuali_dipilih() {
        let mut host = profile(1, "a", "");
        assert!(!host.needs_guard());
        host.environment = Environment::Prod;
        assert!(host.needs_guard());
        host.sensitive = Some(false);
        assert!(!host.needs_guard());
    }

    #[test]
    fn tersimpan_ke_disk_dan_file_rusak_tidak_ditimpa() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("baru").join("profiles.json");
        let store = ProfileStore::new(path.clone());
        store.update(|all| all.save(profile(1, "a", "G"))).unwrap();
        assert_eq!(store.load().unwrap().find(id(1)).unwrap().group, "G");

        for content in ["{ rusak", r#"{"version":2}"#] {
            fs::write(&path, content).unwrap();

            assert!(store.update(|all| all.save(profile(2, "b", ""))).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), content);
        }
    }
}
