//! Profil host (`profiles.json`), dengan field dan arti yang sama seperti versi Java. Tidak boleh berisi secret.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::files::write_atomic;
use crate::json::or_default;
use crate::os::OsInfo;

const VERSION: u32 = 1;
/// Versi file Ekspor, sama dengan `ProfileTransfer.VERSION` versi Java.
const EXPORT_VERSION: u32 = 1;
const MAX_JUMPS: usize = 4;
/// Sama dengan versi Java.
const MAX_RECENT: usize = 5;
const MAX_GROUP_NAME: usize = 64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AuthMethod {
    Key,
    /// Key default di `~/.ssh`, lalu password.
    #[default]
    Agent,
    Password,
}

/// Cara menyambung, seperti `Protocol` versi Java. Selain SSH hanya membuka panel file, dengan password (ADR 0018).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Protocol {
    /// Terminal dan SFTP.
    #[default]
    Ssh,
    /// FTP dengan TLS eksplisit (`AUTH TLS`), biasanya port 21.
    Ftps,
    /// FTP dengan TLS sejak awal, biasanya port 990.
    FtpsImplicit,
    /// FTP tanpa enkripsi: username, password, dan isi file terbaca di jaringan.
    Ftp,
}

impl Protocol {
    pub fn is_ftp(self) -> bool {
        self != Self::Ssh
    }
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
    /// Kalau `user_id` terisi, ini salinan username profil user itu.
    pub username: String,
    /// Profil user yang username dan password-nya dipakai host ini (ADR 0023).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<Uuid>,
    #[serde(default, deserialize_with = "or_default")]
    pub protocol: Protocol,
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
    /// Hasil deteksi OS saat tersambung. Diisi lewat [`Profiles::set_os`], bukan dari form.
    #[serde(
        default,
        deserialize_with = "crate::os::lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub os: Option<OsInfo>,
    /// Field yang belum dipakai versi ini, misalnya `autoSudo`; dipertahankan saat disimpan.
    #[serde(flatten)]
    other: Map<String, Value>,
}

/// Username yang dipakai bersama oleh beberapa host. Password-nya ada di vault dengan `id` ini.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    pub id: Uuid,
    pub name: String,
    pub username: String,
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
    #[error("Jump host harus host SSH")]
    JumpNotSsh,
    #[error("Host FTP hanya punya panel file, tanpa terminal")]
    NotSsh,
    #[error("Jump host berputar kembali ke host yang sama, atau rantainya terlalu panjang")]
    JumpLoop,
    #[error("Masih dipakai sebagai jump host oleh: {0}")]
    UsedAsJump(String),
    #[error("Host tidak ditemukan")]
    NotFound,
    #[error("Id host sudah dipakai")]
    IdTaken,
    #[error("Profil user tidak ditemukan. Pilih ulang di pengaturan host")]
    UserNotFound,
    #[error("Profil user dengan nama itu sudah ada")]
    UserExists,
    #[error("Grup tidak ditemukan")]
    GroupNotFound,
    #[error("Grup dengan nama itu sudah ada")]
    GroupExists,
    #[error("Nama grup tidak boleh berisi / atau \\")]
    GroupSeparator,
    #[error("Nama grup paling panjang {MAX_GROUP_NAME} karakter")]
    GroupTooLong,
    #[error("Daftar host gagal dibaca: {0}")]
    Read(#[source] io::Error),
    #[error("Isi daftar host rusak: {0}")]
    Corrupt(String),
    #[error("Bukan file profil TermUL")]
    NotProfiles,
    #[error("Tidak ada host yang diekspor")]
    NothingToExport,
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
        self.username = checked_username(&self.username)?;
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
        if spaced(&self.host) {
            return Err(ProfileError::InvalidText("Alamat host"));
        }
        // Folder awal diketik ke shell, jadi baris baru di dalamnya akan menjalankan perintah lain.
        let directory = self.initial_directory.as_deref().unwrap_or_default();
        if directory.contains(char::is_control) {
            return Err(ProfileError::InvalidText("Folder awal"));
        }
        if self.port == 0 {
            return Err(ProfileError::InvalidPort);
        }
        if self.protocol.is_ftp() {
            // FTP hanya mengenal password, dan tidak bisa lewat jump host.
            self.auth_method = AuthMethod::Password;
            self.private_key_path = None;
            self.jump_host_id = None;
        }
        if self.auth_method == AuthMethod::Key && self.private_key_path.is_none() {
            return Err(ProfileError::Missing("File private key"));
        }
        Ok(self)
    }
}

fn spaced(text: &str) -> bool {
    text.contains(|c: char| c.is_whitespace() || c.is_control())
}

fn checked_username(username: &str) -> Result<String, ProfileError> {
    let username = required(username, "Username")?;
    if spaced(&username) {
        return Err(ProfileError::InvalidText("Username"));
    }
    Ok(username)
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

fn checked_group(group: &str) -> Result<String, ProfileError> {
    let group = normalize_group(group);
    if group.contains(char::is_control) {
        return Err(ProfileError::InvalidText("Nama grup"));
    }
    let too_long = |name: &str| name.chars().count() > MAX_GROUP_NAME;
    if group.split('/').any(too_long) {
        return Err(ProfileError::GroupTooLong);
    }
    Ok(group)
}

/// Kosong untuk grup teratas.
fn parent(group: &str) -> &str {
    group.rsplit_once('/').map_or("", |(parent, _)| parent)
}

/// Grup itu sendiri atau salah satu subgrupnya.
fn is_within(group: &str, ancestor: &str) -> bool {
    let rest = group.strip_prefix(ancestor);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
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
    #[serde(
        default,
        deserialize_with = "or_default",
        skip_serializing_if = "Vec::is_empty"
    )]
    users: Vec<UserProfile>,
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
            users: Vec::new(),
            favorites: Vec::new(),
            recent: Vec::new(),
            group_order: Vec::new(),
            profile_order: Vec::new(),
            other: Map::new(),
        }
    }
}

/// Grup beserta host yang tepat di dalamnya, sesuai urutan tampil.
#[derive(Debug, PartialEq)]
pub struct HostGroup {
    pub name: String,
    pub hosts: Vec<HostProfile>,
}

/// Perubahan dari pengelola host, selain menyimpan dan menghapus host.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Change {
    SetFavorite {
        id: Uuid,
        favorite: bool,
    },
    /// Salinan tepat di bawah aslinya. Favorit dan secret tidak ikut.
    Duplicate {
        id: Uuid,
        copy: Uuid,
        name: String,
    },
    /// `group` kosong berarti tanpa grup.
    MoveHosts {
        ids: Vec<Uuid>,
        group: String,
    },
    /// Urutan baru untuk host di satu grup.
    OrderHosts {
        ids: Vec<Uuid>,
    },
    /// `group` boleh berupa path, misalnya `Produksi/Backend`.
    AddGroup {
        group: String,
    },
    /// `name` hanya bagian terakhir dari path.
    RenameGroup {
        group: String,
        name: String,
    },
    /// Beserta subgrupnya. Host di dalamnya menjadi tanpa grup.
    DeleteGroup {
        group: String,
    },
    /// Satu langkah di antara grup yang seinduk.
    ShiftGroup {
        group: String,
        up: bool,
    },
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
        let mut profiles: Self = serde_json::from_slice(bytes)
            .map_err(|error| ProfileError::Corrupt(error.to_string()))?;
        if profiles.version > VERSION {
            return Err(ProfileError::NewerVersion);
        }
        let mut ids = HashSet::new();
        if !profiles.profiles.iter().all(|p| ids.insert(p.id)) {
            return Err(ProfileError::Corrupt("ada id yang sama".to_owned()));
        }
        profiles.sync_users();
        Ok(profiles)
    }

    /// Urut nama.
    pub fn users(&self) -> Vec<UserProfile> {
        let mut users = self.users.clone();
        users.sort_by_key(|user| user.name.to_lowercase());
        users
    }

    pub fn find_user(&self, id: Uuid) -> Option<&UserProfile> {
        self.users.iter().find(|user| user.id == id)
    }

    /// Menyalin username profil user ke host yang memakainya, dan melepas host dari profil user yang sudah tidak ada.
    fn sync_users(&mut self) {
        for host in &mut self.profiles {
            let Some(id) = host.user_id else { continue };
            match self.users.iter().find(|user| user.id == id) {
                Some(user) => host.username.clone_from(&user.username),
                None => host.user_id = None,
            }
        }
    }

    /// Menambah, atau mengganti yang id-nya sama beserta username semua host yang memakainya.
    pub fn save_user(&mut self, user: UserProfile) -> Result<(), ProfileError> {
        let user = UserProfile {
            id: user.id,
            name: required(&user.name, "Nama")?,
            username: checked_username(&user.username)?,
        };
        let name = user.name.to_lowercase();
        let mut others = self.users.iter().filter(|other| other.id != user.id);
        if others.any(|other| other.name.to_lowercase() == name) {
            return Err(ProfileError::UserExists);
        }
        match self.users.iter_mut().find(|other| other.id == user.id) {
            Some(existing) => *existing = user,
            None => self.users.push(user),
        }
        self.sync_users();
        Ok(())
    }

    /// Host yang memakainya tetap ada dengan username yang sama, tetapi password-nya ditanyakan lagi saat menyambung.
    pub fn delete_user(&mut self, id: Uuid) {
        self.users.retain(|user| user.id != id);
        self.sync_users();
    }

    pub fn find(&self, id: Uuid) -> Option<&HostProfile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }

    pub fn get(&self, id: Uuid) -> Result<&HostProfile, ProfileError> {
        self.find(id).ok_or(ProfileError::NotFound)
    }

    /// Host itu sendiri, diikuti jump host-nya dari yang terdekat ke tujuan. Jump host yang hilang adalah error, bukan
    /// alasan untuk menyambung langsung.
    pub fn route(&self, id: Uuid) -> Result<Vec<&HostProfile>, ProfileError> {
        let mut route = vec![self.get(id)?];
        while let Some(next) = route.last().and_then(|profile| profile.jump_host_id) {
            if route.len() > MAX_JUMPS || route.iter().any(|profile| profile.id == next) {
                return Err(ProfileError::JumpLoop);
            }
            let jump = self.find(next).ok_or(ProfileError::JumpNotFound)?;
            if jump.protocol.is_ftp() {
                return Err(ProfileError::JumpNotSsh);
            }
            route.push(jump);
        }
        Ok(route)
    }

    pub fn favorites(&self) -> &[Uuid] {
        &self.favorites
    }

    /// Yang terakhir dipakai di depan.
    pub fn recent(&self) -> &[Uuid] {
        &self.recent
    }

    /// Semua grup, termasuk yang kosong dan induk yang hanya berisi subgrup.
    fn all_groups(&self) -> Vec<String> {
        let mut names = BTreeSet::new();
        let used = self.profiles.iter().map(|p| &p.group);
        for group in used.chain(&self.groups) {
            let group = normalize_group(group);
            names.extend(
                group
                    .match_indices('/')
                    .map(|(end, _)| group[..end].to_owned()),
            );
            if !group.is_empty() {
                names.insert(group);
            }
        }
        let mut names: Vec<_> = names.into_iter().collect();
        names.sort_by(|a, b| self.compare_groups(a, b));
        names
    }

    /// Semua grup, didahului host tanpa grup kalau ada. Urutan dari user didahulukan, sisanya urut abjad.
    pub fn grouped(&self) -> Vec<HostGroup> {
        let mut names = self.all_groups();
        if self.profiles.iter().any(|p| p.group.is_empty()) {
            names.insert(0, String::new());
        }
        names
            .into_iter()
            .map(|name| {
                let hosts = self.hosts_in(&name).into_iter().cloned().collect();
                HostGroup { name, hosts }
            })
            .collect()
    }

    fn hosts_in(&self, group: &str) -> Vec<&HostProfile> {
        let mut hosts: Vec<_> = self.profiles.iter().filter(|p| p.group == group).collect();
        hosts.sort_by_key(|p| (rank(&self.profile_order, &p.id), p.name.to_lowercase()));
        hosts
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
    pub fn save(&mut self, mut profile: HostProfile) -> Result<(), ProfileError> {
        if let Some(user) = profile.user_id {
            let user = self.find_user(user).ok_or(ProfileError::UserNotFound)?;
            profile.username.clone_from(&user.username);
        }
        let mut profile = profile.normalized()?;
        let id = profile.id;
        let mut changed = self.clone();
        // Field yang tidak dikenal hanya berasal dari file, bukan dari pemanggil.
        match changed.profiles.iter_mut().find(|p| p.id == id) {
            Some(existing) => {
                profile.other = std::mem::take(&mut existing.other);
                profile.os = existing.os.take();
                *existing = profile;
            }
            None => {
                profile.other = Map::new();
                profile.os = None;
                changed.profiles.push(profile);
            }
        }
        changed.route(id)?;
        *self = changed;
        Ok(())
    }

    /// Menghapus semuanya, atau tidak satu pun. Ditolak selama masih dipakai sebagai jump host oleh host lain. Versi Java
    /// mengubah pemakainya menjadi koneksi langsung, yang bisa menyambung lewat jaringan yang tidak dimaksud user.
    pub fn delete(&mut self, ids: &[Uuid]) -> Result<(), ProfileError> {
        let users = self.profiles.iter().filter(|p| {
            !ids.contains(&p.id) && p.jump_host_id.is_some_and(|jump| ids.contains(&jump))
        });
        let users: Vec<_> = users.map(|p| p.name.as_str()).collect();
        if !users.is_empty() {
            return Err(ProfileError::UsedAsJump(users.join(", ")));
        }
        self.profiles.retain(|p| !ids.contains(&p.id));
        for list in [
            &mut self.favorites,
            &mut self.recent,
            &mut self.profile_order,
        ] {
            list.retain(|id| !ids.contains(id));
        }
        Ok(())
    }

    /// Menyimpan OS hasil deteksi. `true` kalau berubah.
    pub fn set_os(&mut self, id: Uuid, os: OsInfo) -> Result<bool, ProfileError> {
        let host = self
            .profiles
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(ProfileError::NotFound)?;
        let changed = host.os.as_ref() != Some(&os);
        host.os = Some(os);
        Ok(changed)
    }

    pub fn mark_used(&mut self, id: Uuid) {
        if self.find(id).is_some() {
            self.recent.retain(|other| *other != id);
            self.recent.insert(0, id);
            self.recent.truncate(MAX_RECENT);
        }
    }

    pub fn apply(&mut self, change: Change) -> Result<(), ProfileError> {
        match change {
            Change::SetFavorite { id, favorite } => {
                self.get(id)?;
                self.favorites.retain(|other| *other != id);
                if favorite {
                    self.favorites.push(id);
                }
            }
            Change::Duplicate { id, copy, name } => self.duplicate(id, copy, &name)?,
            Change::MoveHosts { ids, group } => {
                let group = checked_group(&group)?;
                for host in &mut self.profiles {
                    if ids.contains(&host.id) {
                        host.group.clone_from(&group);
                    }
                }
            }
            Change::OrderHosts { ids } => {
                for id in &ids {
                    self.get(*id)?;
                }
                put_last(&mut self.profile_order, ids);
            }
            Change::AddGroup { group } => {
                let group = checked_group(&group)?;
                if group.is_empty() {
                    return Err(ProfileError::Missing("Nama grup"));
                }
                if self.has_group(&group, None) {
                    return Err(ProfileError::GroupExists);
                }
                self.groups.insert(group);
            }
            Change::RenameGroup { group, name } => self.rename_group(&group, &name)?,
            Change::DeleteGroup { group } => {
                self.existing_group(&group)?;
                for host in &mut self.profiles {
                    if is_within(&host.group, &group) {
                        host.group.clear();
                    }
                }
                self.groups.retain(|other| !is_within(other, &group));
                self.group_order.retain(|other| !is_within(other, &group));
            }
            Change::ShiftGroup { group, up } => {
                self.existing_group(&group)?;
                let mut siblings = self.all_groups();
                siblings.retain(|other| parent(other) == parent(&group));
                let from = rank(&siblings, &group);
                let to = if up {
                    from.checked_sub(1)
                } else {
                    Some(from + 1)
                };
                if let Some(to) = to.filter(|to| *to < siblings.len()) {
                    siblings.swap(from, to);
                    put_last(&mut self.group_order, siblings);
                }
            }
        }
        Ok(())
    }

    fn duplicate(&mut self, id: Uuid, copy: Uuid, name: &str) -> Result<(), ProfileError> {
        if self.find(copy).is_some() {
            return Err(ProfileError::IdTaken);
        }
        let mut host = self.get(id)?.clone();
        host.id = copy;
        host.name = required(name, "Nama")?;
        // Urutan yang sekarang tampil dikunci dulu, supaya host lain tidak bergeser.
        let mut order: Vec<_> = self.hosts_in(&host.group).iter().map(|p| p.id).collect();
        order.insert(rank(&order, &id) + 1, copy);
        self.profiles.push(host);
        put_last(&mut self.profile_order, order);
        Ok(())
    }

    fn rename_group(&mut self, group: &str, name: &str) -> Result<(), ProfileError> {
        self.existing_group(group)?;
        let name = required(name, "Nama grup")?;
        if name.contains(['/', '\\']) {
            return Err(ProfileError::GroupSeparator);
        }
        let renamed = checked_group(&match parent(group) {
            "" => name,
            parent => format!("{parent}/{name}"),
        })?;
        if self.has_group(&renamed, Some(group)) {
            return Err(ProfileError::GroupExists);
        }
        // Grup yang hanya dikenal dari isinya tetap ada.
        self.groups.insert(group.to_owned());
        let rename = |path: &str| match path.strip_prefix(group) {
            Some(rest) if is_within(path, group) => format!("{renamed}{rest}"),
            _ => path.to_owned(),
        };
        self.groups = self.groups.iter().map(|path| rename(path)).collect();
        for path in &mut self.group_order {
            *path = rename(path);
        }
        for host in &mut self.profiles {
            host.group = rename(&host.group);
        }
        Ok(())
    }

    fn existing_group(&self, group: &str) -> Result<(), ProfileError> {
        if self.all_groups().iter().any(|other| other == group) {
            Ok(())
        } else {
            Err(ProfileError::GroupNotFound)
        }
    }

    /// Tanpa membedakan huruf besar, karena dua grup yang hanya beda di situ mudah tertukar.
    fn has_group(&self, group: &str, except: Option<&str>) -> bool {
        let group = group.to_lowercase();
        let mut others = self.all_groups().into_iter();
        others.any(|other| Some(other.as_str()) != except && other.to_lowercase() == group)
    }

    /// Menambahkan isi `profiles.json` versi Java. Host yang sudah ada di sini tidak diubah, jadi aman diulang.
    pub fn import(&mut self, java: &[u8]) -> Result<ImportReport, ProfileError> {
        Ok(self.merge(Self::parse(java)?))
    }

    /// Menambahkan isi file pilihan user: hasil Ekspor versi Java, atau sebuah `profiles.json`. Host yang sudah ada di
    /// sini tidak diubah.
    pub fn import_file(&mut self, file: &[u8]) -> Result<ImportReport, ProfileError> {
        /// Yang berbeda dari `profiles.json`: file Ekspor menyebut grupnya `folders`, sudah terurut.
        #[derive(Deserialize)]
        struct Exported {
            #[serde(rename = "profiles")]
            _profiles: Vec<IgnoredAny>,
            #[serde(default, deserialize_with = "or_default")]
            folders: Vec<String>,
        }
        let Exported { folders, .. } =
            serde_json::from_slice(file).map_err(|_| ProfileError::NotProfiles)?;
        let mut source = Self::parse(file)?;

        // File-nya bisa berasal dari orang lain. Field yang belum dikenal, misalnya auto-sudo, tidak boleh ikut aktif.
        for profile in &mut source.profiles {
            profile.other.clear();
        }
        let checked = |groups: Vec<String>| groups.iter().flat_map(|g| checked_group(g)).collect();
        source.group_order.splice(..0, folders.iter().cloned());
        source.group_order = checked(source.group_order);
        let mut groups: Vec<_> = source.groups.into_iter().chain(folders).collect();
        groups.retain(|group| !normalize_group(group).is_empty());
        source.groups = checked(groups).into_iter().collect();
        source.recent.clear();
        // Urutan dari file akan mendahului semua yang belum diurutkan user, jadi hanya untuk daftar yang masih kosong.
        if !self.profiles.is_empty() {
            source.group_order.clear();
            source.profile_order.clear();
        }
        Ok(self.merge(source))
    }

    /// Isi file Ekspor untuk host `ids`, dengan urutan itu. Bentuknya sama dengan file Ekspor versi Java
    /// (`ProfileTransfer.ExportFile`), jadi bisa diimpor balik oleh kedua versi. Tidak berisi secret, karena profil memang
    /// tidak menyimpannya.
    pub fn export(&self, ids: &[Uuid]) -> Result<Vec<u8>, ProfileError> {
        /// `snippets` selalu `null`: versi ini belum punya snippet.
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct ExportFile {
            version: u32,
            folders: Vec<String>,
            profiles: Vec<HostProfile>,
            favorites: Vec<Uuid>,
            profile_order: Vec<Uuid>,
            snippets: Option<()>,
        }

        let mut chosen = HashSet::new();
        let profiles: Vec<_> = ids
            .iter()
            .filter(|id| chosen.insert(**id))
            .filter_map(|id| self.find(*id))
            // Profil user hanya ada di komputer ini; username-nya sudah ikut di host.
            .map(|host| HostProfile {
                user_id: None,
                ..host.clone()
            })
            .collect();
        if profiles.is_empty() {
            return Err(ProfileError::NothingToExport);
        }
        let only_chosen = |list: &[Uuid]| {
            list.iter()
                .copied()
                .filter(|id| chosen.contains(id))
                .collect()
        };
        let file = ExportFile {
            version: EXPORT_VERSION,
            folders: self.all_groups(),
            favorites: only_chosen(&self.favorites),
            profile_order: only_chosen(&self.profile_order),
            profiles,
            snippets: None,
        };
        serde_json::to_vec_pretty(&file).map_err(|error| ProfileError::Corrupt(error.to_string()))
    }

    fn merge(&mut self, source: Self) -> ImportReport {
        let mut report = ImportReport::default();
        for mut profile in source.profiles {
            // Profil user tidak ikut diimpor. File dari orang lain juga tidak boleh menunjuk password yang ada di sini.
            profile.user_id = None;
            if self.find(profile.id).is_some() {
                report.existing += 1;
                continue;
            }
            let name = profile.name.clone();
            match profile.normalized() {
                Ok(profile) => {
                    self.profiles.push(profile);
                    report.added += 1;
                }
                Err(error) => report.skipped.push(SkippedHost {
                    name,
                    reason: error.to_string(),
                }),
            }
        }
        self.groups.extend(source.groups);
        append_new(&mut self.group_order, source.group_order);
        let ids: HashSet<_> = self.profiles.iter().map(|profile| profile.id).collect();
        for (ours, theirs) in [
            (&mut self.favorites, source.favorites),
            (&mut self.recent, source.recent),
            (&mut self.profile_order, source.profile_order),
        ] {
            append_new(ours, theirs);
            ours.retain(|id| ids.contains(id));
        }
        report
    }
}

/// Posisi di urutan yang diatur user; yang tidak tercantum menyusul di belakang.
fn rank<T: PartialEq>(order: &[T], item: &T) -> usize {
    order.iter().position(|o| o == item).unwrap_or(usize::MAX)
}

/// Hanya urutan di antara `items` yang berubah; posisinya terhadap yang lain tidak berpengaruh.
fn put_last<T: PartialEq>(order: &mut Vec<T>, items: Vec<T>) {
    order.retain(|item| !items.contains(item));
    append_new(order, items);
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
    /// Profil "Quick connect": hanya di memori selama tab-nya terbuka, dan tidak pernah ditulis ke file.
    temporary: Mutex<HashMap<Uuid, HostProfile>>,
}

impl ProfileStore {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            writing: Mutex::new(()),
            temporary: Mutex::new(HashMap::new()),
        }
    }

    fn temporary(&self) -> MutexGuard<'_, HashMap<Uuid, HostProfile>> {
        self.temporary
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Menambah profil sementara, diperiksa sama seperti profil yang disimpan. Jump host-nya harus profil tersimpan.
    /// Hasilnya profil yang sudah dirapikan.
    pub fn add_temporary(&self, profile: HostProfile) -> Result<HostProfile, ProfileError> {
        let id = profile.id;
        let mut checked = self.load()?;
        if checked.find(id).is_some() || self.is_temporary(id) {
            return Err(ProfileError::IdTaken);
        }
        checked.save(profile)?;
        let profile = checked.get(id)?.clone();
        self.temporary().insert(id, profile.clone());
        Ok(profile)
    }

    /// Dipanggil saat tab terakhir yang memakainya ditutup.
    pub fn remove_temporary(&self, id: Uuid) {
        self.temporary().remove(&id);
    }

    pub fn is_temporary(&self, id: Uuid) -> bool {
        self.temporary().contains_key(&id)
    }

    /// Profil tersimpan ditambah profil sementara, untuk menyambung dan untuk nama host sebuah tab. Untuk mengubah
    /// profil tetap lewat [`ProfileStore::update`], yang tidak pernah melihat profil sementara.
    pub fn load_with_temporary(&self) -> Result<Profiles, ProfileError> {
        let mut profiles = self.load()?;
        let temporary = self.temporary();
        let added = temporary
            .values()
            .filter(|profile| profiles.find(profile.id).is_none());
        let added: Vec<_> = added.cloned().collect();
        profiles.profiles.extend(added);
        profiles.sync_users();
        Ok(profiles)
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
    fn impor_membawa_ftp_dan_mempertahankan_field_lain() {
        let mut profiles = Profiles::default();

        let report = profiles.import(JAVA.as_bytes()).unwrap();

        assert_eq!((report.added, report.existing), (3, 0));
        assert!(report.skipped.is_empty());
        assert_eq!(profiles.favorites, [id(3), id(1)]);
        let ftp = profiles.find(id(3)).unwrap();
        assert_eq!(
            (ftp.protocol, ftp.auth_method),
            (Protocol::Ftps, AuthMethod::Password)
        );
        assert_eq!(profiles.find(id(1)).unwrap().protocol, Protocol::Ssh);
        let route = profiles.route(id(1)).unwrap();
        assert_eq!(route.len(), 2);
        assert_eq!(route[1].name, "bastion");
        assert!(route[0].needs_guard());
        assert_eq!(route[0].other["autoSudo"], true);
    }

    fn with_user(username: &str) -> Profiles {
        let mut profiles = with(vec![profile(1, "web", ""), profile(2, "db", "")]);
        save_user(&mut profiles, 7, "Deploy", username).unwrap();
        for number in [1, 2] {
            let mut host = profiles.get(id(number)).unwrap().clone();
            host.user_id = Some(id(7));
            host.username = String::new();
            profiles.save(host).unwrap();
        }
        profiles
    }

    fn save_user(
        profiles: &mut Profiles,
        number: u128,
        name: &str,
        username: &str,
    ) -> Result<(), ProfileError> {
        let user = UserProfile {
            id: id(number),
            name: name.to_owned(),
            username: username.to_owned(),
        };
        profiles.save_user(user)
    }

    #[test]
    fn username_host_mengikuti_profil_user() {
        let mut profiles = with_user("deploy");
        assert_eq!(profiles.get(id(1)).unwrap().username, "deploy");

        save_user(&mut profiles, 7, "Deploy", "deploy2").unwrap();

        for number in [1, 2] {
            assert_eq!(profiles.get(id(number)).unwrap().username, "deploy2");
        }
        let bytes = serde_json::to_vec(&profiles).unwrap();
        assert_eq!(Profiles::parse(&bytes).unwrap(), profiles);
    }

    #[test]
    fn profil_user_yang_dihapus_melepas_host_tanpa_mengubah_username() {
        let mut profiles = with_user("deploy");

        profiles.delete_user(id(7));

        let host = profiles.get(id(1)).unwrap();
        assert_eq!((host.user_id, host.username.as_str()), (None, "deploy"));
        assert!(profiles.users().is_empty());
        let mut host = host.clone();
        host.user_id = Some(id(7));
        assert!(matches!(
            profiles.save(host),
            Err(ProfileError::UserNotFound)
        ));
    }

    #[test]
    fn profil_user_diperiksa_sebelum_disimpan() {
        let mut profiles = with_user("deploy");
        let before = profiles.clone();

        assert!(matches!(
            save_user(&mut profiles, 8, " deploy ", "lain"),
            Err(ProfileError::UserExists)
        ));
        assert!(save_user(&mut profiles, 8, "", "lain").is_err());
        assert!(save_user(&mut profiles, 8, "Lain", "a b").is_err());
        assert_eq!(profiles, before);
    }

    #[test]
    fn profil_user_tidak_ikut_ekspor_dan_impor() {
        let profiles = with_user("deploy");

        let exported = profiles.export(&[id(1)]).unwrap();
        assert!(!String::from_utf8(exported).unwrap().contains("userId"));

        // File yang sengaja menunjuk profil user di komputer ini.
        let mut target = with(Vec::new());
        save_user(&mut target, 7, "Deploy", "deploy").unwrap();
        target
            .import_file(&serde_json::to_vec(&profiles).unwrap())
            .unwrap();
        assert_eq!(target.get(id(1)).unwrap().user_id, None);
        assert_eq!(target.users().len(), 1);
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

        assert_eq!((report.added, report.existing), (0, 3));
        assert_eq!(profiles, before);
        assert_eq!(profiles.find(id(1)).unwrap().other["autoSudo"], true);
    }

    /// Bentuk file dari Ekspor versi Java.
    const EXPORTED: &str = r#"{
        "version": 1, "folders": ["Zeta", "Alfa/ Dalam", " "], "snippets": null,
        "profiles": [
            {"id": "00000000-0000-0000-0000-000000000001", "name": "web", "group": "Zeta", "host": "h", "port": 22,
             "username": "u", "autoSudo": true},
            {"id": "00000000-0000-0000-0000-000000000002", "name": "arsip", "group": "", "host": "h", "port": 21,
             "username": "u", "protocol": "FTP"}],
        "favorites": ["00000000-0000-0000-0000-000000000001"], "profileOrder": []
    }"#;

    #[test]
    fn impor_file_ekspor_membawa_grup_tetapi_tidak_mengaktifkan_auto_sudo() {
        let mut profiles = Profiles::default();

        let report = profiles.import_file(EXPORTED.as_bytes()).unwrap();

        assert_eq!((report.added, report.skipped.len()), (2, 0));
        assert!(profiles.find(id(1)).unwrap().other.is_empty());
        assert_eq!(profiles.find(id(2)).unwrap().protocol, Protocol::Ftp);
        assert_eq!(profiles.favorites, [id(1)]);
        // "" untuk host FTP yang tanpa grup.
        assert_eq!(group_names(&profiles), ["", "Zeta", "Alfa", "Alfa/Dalam"]);
    }

    #[test]
    fn impor_file_tidak_menggeser_yang_sudah_ada() {
        let mut profiles = Profiles::default();
        profiles.save(profile(5, "lama", "Beta")).unwrap();

        profiles.import_file(EXPORTED.as_bytes()).unwrap();
        let before = profiles.clone();
        let report = profiles.import_file(EXPORTED.as_bytes()).unwrap();

        assert_eq!(
            group_names(&profiles),
            ["", "Alfa", "Alfa/Dalam", "Beta", "Zeta"]
        );
        assert_eq!((report.added, report.existing), (0, 2));
        assert_eq!(profiles, before);
    }

    #[test]
    fn file_lain_ditolak() {
        for file in [
            "",
            "bukan json",
            "[]",
            "{}",
            r#"{"version":1,"profiles":3}"#,
        ] {
            let mut profiles = Profiles::default();
            let result = profiles.import_file(file.as_bytes());
            assert!(matches!(result, Err(ProfileError::NotProfiles)), "{file}");
        }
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

        let refused = profiles.delete(&[id(1)]);
        assert!(matches!(refused, Err(ProfileError::UsedAsJump(names)) if names == "db"));

        profiles.delete(&[id(1), id(2)]).unwrap();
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

        let names: Vec<_> = groups.iter().map(|group| group.name.as_str()).collect();
        assert_eq!(names, ["", "Zeta", "alfa", "alfa/Sub", "Alfa Dua"]);
        let hosts: Vec<_> = groups[1].hosts.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(hosts, ["c", "A", "b"]);
    }

    fn group_names(profiles: &Profiles) -> Vec<String> {
        profiles.grouped().into_iter().map(|g| g.name).collect()
    }

    fn host_names(profiles: &Profiles, group: &str) -> Vec<String> {
        let hosts = profiles.hosts_in(group);
        hosts.into_iter().map(|p| p.name.clone()).collect()
    }

    fn rename(group: &str, name: &str) -> Change {
        Change::RenameGroup {
            group: group.to_owned(),
            name: name.to_owned(),
        }
    }

    fn add(group: &str) -> Change {
        Change::AddGroup {
            group: group.to_owned(),
        }
    }

    #[test]
    fn grup_kosong_dan_induknya_ikut_tampil() {
        let mut profiles = with(vec![profile(1, "a", "Klien/A")]);

        profiles.apply(add(r" Arsip \ 2020 ")).unwrap();

        let expected = ["Arsip", "Arsip/2020", "Klien", "Klien/A"];
        assert_eq!(group_names(&profiles), expected);
        for taken in ["klien", "Arsip/2020", " "] {
            assert!(profiles.apply(add(taken)).is_err(), "{taken:?}");
        }
        let long = "x".repeat(MAX_GROUP_NAME + 1);
        let refused = profiles.apply(add(&long));
        assert!(matches!(refused, Err(ProfileError::GroupTooLong)));
        assert_eq!(group_names(&profiles), expected);
    }

    #[test]
    fn ganti_nama_grup_membawa_isi_subgrup_dan_urutannya() {
        let mut profiles = with(vec![
            profile(1, "a", "A"),
            profile(2, "b", "B/Sub"),
            profile(3, "c", "Beta"),
        ]);
        let shift = Change::ShiftGroup {
            group: "B".to_owned(),
            up: true,
        };
        profiles.apply(shift).unwrap();
        assert_eq!(group_names(&profiles), ["B", "B/Sub", "A", "Beta"]);

        profiles.apply(rename("B", " Z ")).unwrap();
        profiles.apply(rename("Z/Sub", "sub")).unwrap();

        assert_eq!(group_names(&profiles), ["Z", "Z/sub", "A", "Beta"]);
        assert_eq!(profiles.find(id(2)).unwrap().group, "Z/sub");
        assert_eq!(profiles.find(id(3)).unwrap().group, "Beta");
        let before = profiles.clone();
        for (group, name) in [("Z", "a"), ("Z", "x/y"), ("Z", " "), ("Tidak ada", "x")] {
            assert!(profiles.apply(rename(group, name)).is_err(), "{name:?}");
        }
        assert_eq!(profiles, before);
    }

    #[test]
    fn hapus_grup_tidak_menghapus_host() {
        let mut profiles = with(vec![
            profile(1, "a", "Lama"),
            profile(2, "b", "Lama/Sub"),
            profile(3, "c", "Lama Sekali"),
        ]);
        let delete = Change::DeleteGroup {
            group: "Lama".to_owned(),
        };

        profiles.apply(delete).unwrap();

        assert_eq!(group_names(&profiles), ["", "Lama Sekali"]);
        assert_eq!(host_names(&profiles, ""), ["a", "b"]);
    }

    #[test]
    fn grup_paling_ujung_tidak_bergeser() {
        let mut profiles = with(vec![profile(1, "a", "A"), profile(2, "b", "B")]);
        for (group, up) in [("A", true), ("B", false)] {
            let group = group.to_owned();
            profiles.apply(Change::ShiftGroup { group, up }).unwrap();
        }
        assert_eq!(group_names(&profiles), ["A", "B"]);
    }

    #[test]
    fn urutan_dan_grup_host_bisa_diubah() {
        let mut profiles = with(vec![
            profile(1, "a", "G"),
            profile(2, "b", "G"),
            profile(3, "c", "G"),
        ]);
        let ids = vec![id(3), id(1), id(2)];
        profiles.apply(Change::OrderHosts { ids }).unwrap();
        assert_eq!(host_names(&profiles, "G"), ["c", "a", "b"]);

        let change = Change::MoveHosts {
            ids: vec![id(1), id(3)],
            group: "Baru/Sub".to_owned(),
        };
        profiles.apply(change).unwrap();

        assert_eq!(host_names(&profiles, "G"), ["b"]);
        assert_eq!(host_names(&profiles, "Baru/Sub"), ["c", "a"]);
    }

    #[test]
    fn salinan_ada_di_bawah_aslinya_dan_bukan_favorit() {
        let mut original = profile(1, "a", "G");
        original.other.insert("autoSudo".to_owned(), true.into());
        let mut profiles = with(vec![original, profile(2, "b", "G")]);
        profiles.favorites = vec![id(1)];
        let copy = |copy| Change::Duplicate {
            id: id(1),
            copy: id(copy),
            name: "z (salinan)".to_owned(),
        };

        profiles.apply(copy(3)).unwrap();

        assert_eq!(host_names(&profiles, "G"), ["a", "z (salinan)", "b"]);
        assert_eq!(profiles.find(id(3)).unwrap().other["autoSudo"], true);
        assert_eq!(profiles.favorites, [id(1)]);
        assert!(matches!(
            profiles.apply(copy(2)),
            Err(ProfileError::IdTaken)
        ));
    }

    #[test]
    fn favorit_dan_terakhir_dipakai() {
        let mut profiles = with((1..=7).map(|n| profile(n, "a", "")).collect());
        for number in [1, 2, 3, 4, 5, 6, 2, 99] {
            profiles.mark_used(id(number));
        }
        assert_eq!(profiles.recent(), [id(2), id(6), id(5), id(4), id(3)]);

        let favorite = |number, favorite| Change::SetFavorite {
            id: id(number),
            favorite,
        };
        for change in [favorite(2, true), favorite(1, true), favorite(2, true)] {
            profiles.apply(change).unwrap();
        }
        assert_eq!(profiles.favorites(), [id(1), id(2)]);
        profiles.apply(favorite(1, false)).unwrap();
        assert_eq!(profiles.favorites(), [id(2)]);
        assert!(profiles.apply(favorite(99, true)).is_err());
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

    #[test]
    fn profil_sementara_tidak_pernah_tertulis_ke_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profiles.json");
        let store = ProfileStore::new(path.clone());
        store
            .update(|all| all.save(profile(1, "jump", "")))
            .unwrap();

        let mut quick = profile(2, " sementara ", "");
        quick.jump_host_id = Some(id(1));
        let added = store.add_temporary(quick).unwrap();
        assert_eq!(added.name, "sementara", "dirapikan seperti profil biasa");
        assert!(store.is_temporary(id(2)));
        assert!(store.load().unwrap().find(id(2)).is_none());
        let route = store.load_with_temporary().unwrap();
        let route: Vec<_> = route.route(id(2)).unwrap().iter().map(|p| p.id).collect();
        assert_eq!(route, [id(2), id(1)]);

        // Menyimpan profil lain, menandai terakhir dipakai, atau menyimpan OS tidak membawa profil sementara.
        store
            .update(|all| {
                all.mark_used(id(1));
                all.save(profile(3, "lain", ""))
            })
            .unwrap();
        assert!(
            !fs::read_to_string(&path)
                .unwrap()
                .contains(&id(2).to_string())
        );

        store.remove_temporary(id(2));
        assert!(store.load_with_temporary().unwrap().find(id(2)).is_none());
    }

    #[test]
    fn profil_sementara_diperiksa_seperti_profil_biasa() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(dir.path().join("profiles.json"));
        store.update(|all| all.save(profile(1, "a", ""))).unwrap();

        let mut missing_jump = profile(2, "b", "");
        missing_jump.jump_host_id = Some(id(9));
        assert!(matches!(
            store.add_temporary(missing_jump),
            Err(ProfileError::JumpNotFound)
        ));
        let mut spaced = profile(3, "c", "");
        spaced.host = "a b".into();
        assert!(matches!(
            store.add_temporary(spaced),
            Err(ProfileError::InvalidText(_))
        ));
        // Id profil tersimpan tidak bisa dipakai, jadi profil sementara tidak pernah menutupi profil tersimpan.
        assert!(matches!(
            store.add_temporary(profile(1, "x", "")),
            Err(ProfileError::IdTaken)
        ));
        assert!(!store.is_temporary(id(2)) && !store.is_temporary(id(3)));
    }

    #[test]
    fn ekspor_berbentuk_file_ekspor_versi_java() {
        let mut profiles = Profiles::default();
        profiles.import(JAVA.as_bytes()).unwrap();

        let file: Value =
            serde_json::from_slice(&profiles.export(&[id(2), id(1), id(2), id(99)]).unwrap())
                .unwrap();

        assert_eq!(file["version"], 1);
        assert_eq!(file["snippets"], Value::Null);
        let names: Vec<_> = file["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].clone())
            .collect();
        assert_eq!(
            names,
            ["bastion", "db"],
            "urutan dari pemanggil, tanpa duplikat atau id yang tidak ada"
        );
        assert_eq!(
            file["favorites"],
            serde_json::json!([id(1)]),
            "hanya favorit yang ikut diekspor"
        );
        assert_eq!(
            file["folders"],
            serde_json::json!(["Produksi", "Produksi/Data", "Kosong"]),
            "urutan tampil"
        );
        // Field yang hanya dipakai versi Java tetap ikut, seperti ekspor versi Java.
        assert_eq!(file["profiles"][1]["autoSudo"], true);
        assert!(file.get("recent").is_none() && file.get("groups").is_none());
    }

    #[test]
    fn hasil_ekspor_bisa_diimpor_lagi() {
        let mut source = with(vec![profile(1, "a", "Tim/Web"), profile(2, "b", "")]);
        source
            .apply(Change::SetFavorite {
                id: id(2),
                favorite: true,
            })
            .unwrap();
        let file = source.export(&[id(1), id(2)]).unwrap();

        let mut target = Profiles::default();
        let report = target.import_file(&file).unwrap();

        assert_eq!(report.added, 2);
        assert_eq!(target.find(id(1)).unwrap().group, "Tim/Web");
        assert_eq!(target.favorites(), [id(2)]);
    }

    #[test]
    fn ekspor_tanpa_host_ditolak() {
        let profiles = with(vec![profile(1, "a", "")]);
        assert!(matches!(
            profiles.export(&[]),
            Err(ProfileError::NothingToExport)
        ));
        assert!(matches!(
            profiles.export(&[id(9)]),
            Err(ProfileError::NothingToExport)
        ));
    }

    #[test]
    fn host_ftp_selalu_dengan_password_dan_tidak_bisa_menjadi_jump_host() {
        let mut ftp = profile(2, "ftp", "");
        ftp.protocol = Protocol::Ftps;
        ftp.auth_method = AuthMethod::Key;
        ftp.private_key_path = Some("C:\\key".to_owned());
        ftp.jump_host_id = Some(id(3));
        let mut profiles = with(vec![profile(3, "c", "")]);
        profiles.save(ftp).unwrap();
        let saved = profiles.find(id(2)).unwrap();
        assert_eq!(
            (
                saved.auth_method,
                &saved.private_key_path,
                saved.jump_host_id
            ),
            (AuthMethod::Password, &None, None)
        );
        assert!(
            serde_json::to_string(saved)
                .unwrap()
                .contains(r#""protocol":"FTPS""#)
        );

        let mut ssh = profile(1, "ssh", "");
        ssh.jump_host_id = Some(id(2));
        assert!(matches!(profiles.save(ssh), Err(ProfileError::JumpNotSsh)));
    }

    #[test]
    fn os_hanya_dari_deteksi_dan_ikut_tersalin() {
        let mut stored = profile(1, "a", "G");
        stored.os =
            serde_json::from_value(serde_json::json!({"id": "debian", "versionId": "12"})).ok();
        let mut profiles = with(vec![stored.clone(), profile(2, "b", "G")]);

        // Form tidak bisa mengganti atau menghapus OS.
        let mut edited = stored.clone();
        edited.os = None;
        profiles.save(edited).unwrap();
        assert_eq!(profiles.find(id(1)).unwrap().os, stored.os);
        let mut new = profile(5, "e", "G");
        new.os = stored.os.clone();
        profiles.save(new).unwrap();
        assert_eq!(profiles.find(id(5)).unwrap().os, None);

        let alpine = OsInfo::parse("ID=alpine").unwrap();
        assert!(profiles.set_os(id(2), alpine.clone()).unwrap());
        assert!(!profiles.set_os(id(2), alpine.clone()).unwrap());
        assert!(matches!(
            profiles.set_os(id(9), alpine),
            Err(ProfileError::NotFound)
        ));

        let copy = Change::Duplicate {
            id: id(1),
            copy: id(3),
            name: "c".to_owned(),
        };
        profiles.apply(copy).unwrap();
        assert_eq!(profiles.find(id(3)).unwrap().os, stored.os);
    }

    #[test]
    fn os_lama_kosong_atau_rusak_dibaca_sebagai_belum_terdeteksi() {
        let read = |os: serde_json::Value| {
            let host: HostProfile = serde_json::from_value(serde_json::json!({
                "id": id(1), "name": "a", "host": "h", "port": 22, "username": "u", "os": os
            }))
            .unwrap();
            host.os
        };
        assert_eq!(read(serde_json::Value::Null), None);
        assert_eq!(read(serde_json::json!({"id": "<x>"})), None);
        assert_eq!(read(serde_json::json!("ubuntu")), None);
        assert_eq!(
            read(serde_json::json!({"id": "ubuntu"})).map(|os| os.id),
            Some("ubuntu".into())
        );
        assert!(
            !serde_json::to_string(&profile(1, "a", ""))
                .unwrap()
                .contains("\"os\"")
        );
    }
}
