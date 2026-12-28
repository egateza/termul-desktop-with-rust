//! Login dengan secret dari vault. Vault dibuka saat dibutuhkan, lalu terkunci lagi setelah lama tidak dipakai.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{State, WebviewWindow};
use termul_core::files::write_atomic;
use termul_core::profile::{ProfileError, ProfileStore, Profiles, UserProfile};
use termul_core::{AppPaths, Secret};
use termul_ssh::host_key::HostKeyInfo;
use termul_ssh::{Answer, Prompter, Target};
use termul_vault::{DataKey, KeyProtector, KeyProtectorError, SecretType, VaultError, VaultFile};
use tokio::sync::Mutex;
use tokio::task::{JoinError, spawn_blocking};
use tokio::time::{Instant, sleep_until};
use uuid::Uuid;

use crate::prompts::NativePrompter;
use crate::texts;

/// Form host baru, dan form profil user baru yang dibuka di atasnya.
const MAX_DRAFTS: usize = 2;

const IDLE_LOCK: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error("File vault gagal diakses: {0}")]
    Io(#[from] io::Error),
    #[error("Proses vault terhenti")]
    Stopped(#[from] JoinError),
    #[error(transparent)]
    Protector(#[from] KeyProtectorError),
    #[error(transparent)]
    Profiles(#[from] ProfileError),
}

/// Password tersimpan yang bisa dikirim ke prompt di terminal. Isinya tidak ikut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InjectChoice {
    kind: SecretKind,
    /// Pemilik password-nya; kosong = host di tab itu, termasuk lewat profil user yang dipakainya.
    user: Option<UserProfile>,
}

/// Pertanyaan ke user tentang vault itu sendiri.
pub trait VaultDialogs: Send + Sync {
    /// `purpose` menyebut secret yang akan dipakai. `None` berarti user membatalkan.
    fn master_password<'a>(&'a self, purpose: &'a str, attempt: u32) -> Answer<'a, Option<Secret>>;

    fn replace_vault(&self) -> Answer<'_, bool>;

    /// Vault belum ada. `true` kalau user mau membuatnya.
    fn create_vault(&self) -> Answer<'_, bool>;

    /// `problem` menjelaskan kenapa isian sebelumnya ditolak.
    fn new_master_password(&self, problem: Option<String>) -> Answer<'_, Option<Secret>>;

    fn repeat_master_password(&self) -> Answer<'_, Option<Secret>>;

    /// Secret yang akan disimpan. `label` menyebut jenis dan host-nya.
    fn new_secret<'a>(&'a self, label: &'a str) -> Answer<'a, Option<Secret>>;

    fn remove_secret<'a>(&'a self, label: &'a str) -> Answer<'a, bool>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SecretKind {
    Login,
    Passphrase,
    Sudo,
    Root,
}

impl SecretKind {
    const ALL: [Self; 4] = [Self::Login, Self::Passphrase, Self::Sudo, Self::Root];

    fn label(self) -> &'static str {
        let texts = texts::current();
        match self {
            Self::Login => texts.login_password,
            Self::Passphrase => texts.key_passphrase,
            Self::Sudo => texts.sudo_password,
            Self::Root => texts.root_password,
        }
    }

    pub const fn secret_type(self) -> SecretType {
        match self {
            Self::Login => SecretType::LoginPassword,
            Self::Passphrase => SecretType::KeyPassphrase,
            Self::Sudo => SecretType::SudoPassword,
            Self::Root => SecretType::RootPassword,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatus {
    exists: bool,
    unlocked: bool,
    /// Dikunci lewat tombol, jadi "Ingat di PC ini" tidak dipakai sampai user membukanya lagi.
    locked_by_user: bool,
    remembered: bool,
    can_remember: bool,
}

#[derive(Debug)]
pub enum Found {
    Secret(Secret),
    Missing,
    /// User batal membuka vault.
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum VaultImport {
    /// Versi Java tidak punya vault.
    Missing,
    Imported,
    Unchanged,
    /// User memilih mempertahankan vault yang sekarang.
    Kept,
}

struct Opened {
    file: VaultFile,
    key: DataKey,
    last_use: Instant,
}

#[derive(Default)]
struct Access {
    opened: Option<Opened>,
    locked_by_user: bool,
}

/// Secret yang sudah diisi untuk host atau profil user yang belum disimpan. Hanya di memori, dan di-zero saat dibuang.
struct Draft {
    id: Uuid,
    secrets: Vec<(SecretKind, Secret)>,
}

pub struct Vault {
    path: PathBuf,
    java_path: PathBuf,
    idle_lock: Duration,
    protector: Arc<dyn KeyProtector>,
    /// Untuk mengetahui profil user yang dipakai sebuah host.
    profiles: Arc<ProfileStore>,
    access: std::sync::Mutex<Access>,
    /// Satu operasi pada satu waktu, supaya master password tidak ditanyakan dua kali dan tulisan tidak bertabrakan.
    turn: Mutex<()>,
    /// Paling banyak [`MAX_DRAFTS`]; yang terlama dibuang.
    drafts: std::sync::Mutex<Vec<Draft>>,
    on_change: std::sync::Mutex<Option<Channel<VaultStatus>>>,
}

impl Vault {
    pub fn new(
        paths: &AppPaths,
        protector: Arc<dyn KeyProtector>,
        profiles: Arc<ProfileStore>,
    ) -> Self {
        Self {
            path: paths.vault_file(),
            java_path: paths.java_config_dir().join("vault.bin"),
            idle_lock: IDLE_LOCK,
            protector,
            profiles,
            access: std::sync::Mutex::default(),
            turn: Mutex::default(),
            drafts: std::sync::Mutex::default(),
            on_change: std::sync::Mutex::default(),
        }
    }

    /// Vault yang sedang terbuka. Yang sudah melewati batas waktu dikunci di sini juga, tanpa menunggu timer.
    fn access(&self) -> MutexGuard<'_, Access> {
        let mut access = self.access.lock().unwrap_or_else(PoisonError::into_inner);
        let idle = |vault: &Opened| vault.last_use.elapsed() >= self.idle_lock;
        if access.opened.as_ref().is_some_and(idle) {
            access.opened = None;
            log::info!("Vault dikunci otomatis");
        }
        access
    }

    fn os_key_path(&self) -> PathBuf {
        let mut path = self.path.clone().into_os_string();
        path.push(self.protector.blob_suffix());
        path.into()
    }

    fn status(&self) -> VaultStatus {
        let (unlocked, locked_by_user) = {
            let access = self.access();
            (access.opened.is_some(), access.locked_by_user)
        };
        VaultStatus {
            exists: self.path.exists(),
            unlocked,
            locked_by_user,
            remembered: self.os_key_path().exists(),
            can_remember: self.protector.is_available(),
        }
    }

    fn changed(&self) {
        let channel = self.on_change.lock();
        if let Some(channel) = &*channel.unwrap_or_else(PoisonError::into_inner) {
            // Gagal hanya kalau webview sudah ditutup.
            let _ = channel.send(self.status());
        }
    }

    /// Isi vault tanpa membukanya: dari memori kalau sedang terbuka, atau dari disk.
    async fn file(&self) -> Result<Option<VaultFile>, Error> {
        if let Some(vault) = &self.access().opened {
            return Ok(Some(vault.file.clone()));
        }
        let path = self.path.clone();
        let bytes = spawn_blocking(move || read(&path)).await??;
        Ok(bytes.map(|bytes| VaultFile::parse(&bytes)).transpose()?)
    }

    /// Disk dulu, baru memori: kalau gagal ditulis, keduanya tetap sama.
    async fn save(&self, file: VaultFile) -> Result<(), Error> {
        let (path, bytes) = (self.path.clone(), file.to_bytes());
        spawn_blocking(move || write_atomic(&path, &bytes)).await??;
        if let Some(vault) = self.access().opened.as_mut() {
            vault.file = file;
        }
        Ok(())
    }

    /// Pemanggil memegang `turn`. `false` kalau user membatalkan.
    async fn open(
        self: &Arc<Self>,
        purpose: &str,
        dialogs: &dyn VaultDialogs,
    ) -> Result<bool, Error> {
        let locked_by_user = {
            let mut access = self.access();
            if let Some(vault) = access.opened.as_mut() {
                vault.last_use = Instant::now();
                return Ok(true);
            }
            access.locked_by_user
        };
        let Some(file) = self.file().await? else {
            return self.create(dialogs).await;
        };
        if !locked_by_user && let Some(key) = self.os_key(&file).await {
            self.opened(file, key);
            return Ok(true);
        }
        // Tanpa batas percobaan: kalau berhenti sendiri, dialog password SSH berikutnya mudah dikira dialog ini, dan
        // master password terkirim ke server.
        let mut attempt = 1;
        loop {
            let Some(password) = dialogs.master_password(purpose, attempt).await else {
                return Ok(false);
            };
            let locked = file.clone();
            match spawn_blocking(move || locked.unlock(&password)).await? {
                Err(VaultError::WrongPassword) => attempt += 1,
                key => {
                    self.opened(file, key?);
                    return Ok(true);
                }
            }
        }
    }

    /// Key dari "Ingat di PC ini". Kegagalan apa pun berarti master password yang ditanyakan.
    async fn os_key(&self, file: &VaultFile) -> Option<DataKey> {
        let key = self.read_os_key().await;
        key.and_then(|key| Ok(key.map(|key| file.unlock_with_key(key)).transpose()?))
            .inspect_err(|error| log::warn!("\"Ingat di PC ini\" tidak bisa dipakai. {error}"))
            .ok()
            .flatten()
    }

    async fn read_os_key(&self) -> Result<Option<Secret>, Error> {
        let (path, protector) = (self.os_key_path(), Arc::clone(&self.protector));
        spawn_blocking(move || {
            let blob = read(&path)?;
            Ok(blob.map(|blob| protector.unprotect(&blob)).transpose()?)
        })
        .await?
    }

    fn opened(self: &Arc<Self>, file: VaultFile, key: DataKey) {
        *self.access() = Access {
            opened: Some(Opened {
                file,
                key,
                last_use: Instant::now(),
            }),
            locked_by_user: false,
        };
        log::info!("Vault dibuka");
        self.lock_when_idle();
        self.changed();
    }

    async fn create(self: &Arc<Self>, dialogs: &dyn VaultDialogs) -> Result<bool, Error> {
        if !dialogs.create_vault().await {
            return Ok(false);
        }
        let mut problem = None;
        loop {
            let Some(password) = dialogs.new_master_password(problem.take()).await else {
                return Ok(false);
            };
            let Some(repeated) = dialogs.repeat_master_password().await else {
                return Ok(false);
            };
            if password.expose() != repeated.expose() {
                problem = Some(texts::current().master_password_mismatch.to_owned());
                continue;
            }
            match spawn_blocking(move || VaultFile::create(&password)).await? {
                Err(VaultError::WeakPassword) => {
                    problem = Some(texts::current().weak_master_password.to_owned());
                }
                created => {
                    let (file, key) = created?;
                    // Blob yang tertinggal milik vault lain.
                    self.forget_os_key().await?;
                    self.save(file.clone()).await?;
                    self.opened(file, key);
                    return Ok(true);
                }
            }
        }
    }

    /// Id pemilik secret `host` di vault: profil user-nya untuk password login dan sudo, selain itu host itu sendiri.
    async fn owner(&self, host: Uuid, secret_type: SecretType) -> Result<Uuid, Error> {
        Ok(owner_in(&self.load_profiles().await?, host, secret_type))
    }

    async fn load_profiles(&self) -> Result<Profiles, Error> {
        let profiles = Arc::clone(&self.profiles);
        Ok(spawn_blocking(move || profiles.load_with_temporary()).await??)
    }

    pub async fn is_user(&self, id: Uuid) -> Result<bool, Error> {
        Ok(self.load_profiles().await?.find_user(id).is_some())
    }

    /// Password tersimpan yang cocok untuk prompt `prompt` di tab `host`: milik host dulu, lalu profil user. Vault tidak
    /// dibuka. sudo meminta password user itu sendiri, jadi password login ikut ditawarkan; su bisa meminta password user
    /// lain, yaitu password login profil user-nya.
    pub async fn inject_choices(
        &self,
        host: Uuid,
        prompt: SecretKind,
    ) -> Result<Vec<InjectChoice>, Error> {
        let (of_host, of_users): (&[SecretKind], &[SecretKind]) = match prompt {
            SecretKind::Sudo => (
                &[SecretKind::Sudo, SecretKind::Login],
                &[SecretKind::Sudo, SecretKind::Login],
            ),
            SecretKind::Root => (&[SecretKind::Root], &[SecretKind::Login]),
            SecretKind::Login | SecretKind::Passphrase => return Ok(Vec::new()),
        };
        let Some(file) = self.file().await? else {
            return Ok(Vec::new());
        };
        let profiles = self.load_profiles().await?;
        let owner = |kind: SecretKind| owner_in(&profiles, host, kind.secret_type());
        let stored = |id: Uuid, kind: SecretKind| file.contains(id, kind.secret_type());

        let mut choices: Vec<InjectChoice> = of_host
            .iter()
            .filter(|kind| stored(owner(**kind), **kind))
            .map(|kind| InjectChoice {
                kind: *kind,
                user: None,
            })
            .collect();
        for user in profiles.users() {
            for kind in of_users {
                // Password profil user yang dipakai host ini sudah ada di atas.
                let listed = of_host.contains(kind) && owner(*kind) == user.id;
                if !listed && stored(user.id, *kind) {
                    choices.push(InjectChoice {
                        kind: *kind,
                        user: Some(user.clone()),
                    });
                }
            }
        }
        Ok(choices)
    }

    /// Secret yang dipakai `host`, termasuk dari profil user-nya. Vault hanya dibuka kalau secret-nya memang tersimpan.
    pub async fn find(
        self: &Arc<Self>,
        host: Uuid,
        secret_type: SecretType,
        purpose: &str,
        dialogs: &dyn VaultDialogs,
    ) -> Result<Found, Error> {
        let profile = self.owner(host, secret_type).await?;
        let _turn = self.turn.lock().await;
        let file = self.file().await?;
        if !file.is_some_and(|file| file.contains(profile, secret_type)) {
            return Ok(Found::Missing);
        }
        if !self.open(purpose, dialogs).await? {
            return Ok(Found::Cancelled);
        }
        let access = self.access();
        let Some(vault) = &access.opened else {
            return Ok(Found::Cancelled);
        };
        let secret = vault.file.get(&vault.key, profile, secret_type)?;
        Ok(secret.map_or(Found::Missing, Found::Secret))
    }

    /// `false` kalau user membatalkan.
    async fn store(
        self: &Arc<Self>,
        profile: Uuid,
        secret_type: SecretType,
        label: &str,
        dialogs: &dyn VaultDialogs,
    ) -> Result<bool, Error> {
        let _turn = self.turn.lock().await;
        // Password diketik sebelum vault dibuka, supaya vault tidak terkunci sendiri selama dialognya terbuka.
        let Some(secret) = dialogs.new_secret(label).await else {
            return Ok(false);
        };
        self.put(profile, &[(secret_type, secret)], label, dialogs)
            .await
    }

    /// Pemanggil memegang `turn`. Semua secret tersimpan, atau tidak satu pun.
    async fn put(
        self: &Arc<Self>,
        profile: Uuid,
        secrets: &[(SecretType, Secret)],
        label: &str,
        dialogs: &dyn VaultDialogs,
    ) -> Result<bool, Error> {
        if !self
            .open(&(texts::current().for_saving)(label), dialogs)
            .await?
        {
            return Ok(false);
        }
        let file = {
            let access = self.access();
            let Some(vault) = &access.opened else {
                return Ok(false);
            };
            let mut file = vault.file.clone();
            for (secret_type, secret) in secrets {
                file.set(&vault.key, profile, *secret_type, secret)?;
            }
            file
        };
        self.save(file).await?;
        Ok(true)
    }

    fn drafts(&self) -> MutexGuard<'_, Vec<Draft>> {
        self.drafts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Meminta secret untuk host atau profil user yang belum disimpan. Vault belum dibuka. `false` kalau user membatalkan.
    async fn fill_draft(
        &self,
        id: Uuid,
        kind: SecretKind,
        dialogs: &dyn VaultDialogs,
    ) -> Result<bool, Error> {
        let label = (texts::current().unsaved_secret)(kind.label());
        let Some(secret) = dialogs.new_secret(&label).await else {
            return Ok(false);
        };
        if secret.is_empty() {
            return Err(VaultError::InvalidSecret.into());
        }
        let mut drafts = self.drafts();
        // Isian form lain tidak boleh ikut tersimpan ke host ini.
        if let Some(draft) = drafts.iter_mut().find(|draft| draft.id == id) {
            draft.secrets.retain(|(filled, _)| *filled != kind);
            draft.secrets.push((kind, secret));
        } else {
            if drafts.len() >= MAX_DRAFTS {
                drafts.remove(0);
            }
            drafts.push(Draft {
                id,
                secrets: vec![(kind, secret)],
            });
        }
        Ok(true)
    }

    /// Tanpa `kind` berarti semuanya.
    fn discard_draft(&self, id: Uuid, kind: Option<SecretKind>) {
        let mut drafts = self.drafts();
        match kind {
            Some(kind) => {
                for draft in drafts.iter_mut().filter(|draft| draft.id == id) {
                    draft.secrets.retain(|(filled, _)| *filled != kind);
                }
            }
            None => drafts.retain(|draft| draft.id != id),
        }
    }

    /// Memindahkan isian form ke vault, setelah host-nya tersimpan. `false` kalau user batal membuka vault.
    pub async fn store_draft(
        self: &Arc<Self>,
        id: Uuid,
        profile: Uuid,
        host_name: &str,
        dialogs: &dyn VaultDialogs,
    ) -> Result<bool, Error> {
        let draft = {
            let mut drafts = self.drafts();
            let index = drafts.iter().position(|draft| draft.id == id);
            index.map(|index| drafts.remove(index))
        };
        let Some(draft) = draft else {
            return Ok(true);
        };
        let secrets: Vec<_> = draft
            .secrets
            .into_iter()
            .map(|(kind, secret)| (kind.secret_type(), secret))
            .collect();
        if secrets.is_empty() {
            return Ok(true);
        }
        let _turn = self.turn.lock().await;
        let label = (texts::current().host_password)(host_name);
        self.put(profile, &secrets, &label, dialogs).await
    }

    /// Tidak perlu membuka vault: yang dibuang hanya ciphertext-nya.
    async fn remove(&self, profile: Uuid, secret_types: &[SecretType]) -> Result<(), Error> {
        let _turn = self.turn.lock().await;
        let Some(mut file) = self.file().await? else {
            return Ok(());
        };
        let mut removed = false;
        for secret_type in secret_types {
            removed |= file.remove(profile, *secret_type);
        }
        if removed {
            self.save(file).await?;
        }
        Ok(())
    }

    /// Membuang semua secret milik host atau profil user yang dihapus.
    pub async fn forget_profile(&self, profile: Uuid) -> Result<(), Error> {
        self.remove(profile, &SecretType::ALL).await
    }

    async fn lock(&self) {
        let _turn = self.turn.lock().await;
        *self.access() = Access {
            opened: None,
            locked_by_user: true,
        };
        log::info!("Vault dikunci");
        self.changed();
    }

    /// Permintaan user sendiri, jadi key dari OS boleh dipakai lagi walaupun vault tadi dikunci manual.
    async fn unlock(self: &Arc<Self>, dialogs: &dyn VaultDialogs) -> Result<(), Error> {
        let _turn = self.turn.lock().await;
        let was_locked = std::mem::take(&mut self.access().locked_by_user);
        let opened = self.open("membukanya", dialogs).await;
        if !matches!(opened, Ok(true)) {
            self.access().locked_by_user = was_locked;
        }
        opened.map(|_| ())
    }

    async fn remember(
        self: &Arc<Self>,
        remember: bool,
        dialogs: &dyn VaultDialogs,
    ) -> Result<(), Error> {
        let _turn = self.turn.lock().await;
        if !remember {
            self.forget_os_key().await?;
        } else if self.open("mengingatnya di PC ini", dialogs).await? {
            let blob = match &self.access().opened {
                Some(vault) => self.protector.protect(vault.key.secret())?,
                None => return Ok(()),
            };
            let path = self.os_key_path();
            spawn_blocking(move || write_atomic(&path, &blob)).await??;
        }
        self.changed();
        Ok(())
    }

    async fn forget_os_key(&self) -> Result<(), Error> {
        let (path, protector) = (self.os_key_path(), Arc::clone(&self.protector));
        spawn_blocking(move || {
            match fs::remove_file(path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
                _ => {}
            }
            Ok(protector.discard()?)
        })
        .await?
    }

    fn lock_when_idle(self: &Arc<Self>) {
        let vault = Arc::downgrade(self);
        let mut deadline = Instant::now() + self.idle_lock;
        tokio::spawn(async move {
            loop {
                sleep_until(deadline).await;
                let Some(vault) = vault.upgrade() else { return };
                let last_use = vault.access().opened.as_ref().map(|opened| opened.last_use);
                let Some(last_use) = last_use else {
                    vault.changed();
                    return;
                };
                deadline = last_use + vault.idle_lock;
            }
        });
    }

    /// Menyalin vault versi Java apa adanya, tetap terenkripsi. `vault.bin.dpapi` sengaja tidak ikut.
    async fn import(&self, dialogs: &dyn VaultDialogs) -> Result<VaultImport, Error> {
        let _turn = self.turn.lock().await;
        let (path, java_path) = (self.path.clone(), self.java_path.clone());
        let (current, java) =
            spawn_blocking(move || io::Result::Ok((read(&path)?, read(&java_path)?))).await??;
        let Some(java) = java else {
            return Ok(VaultImport::Missing);
        };
        VaultFile::parse(&java)?;
        if current.as_ref() == Some(&java) {
            return Ok(VaultImport::Unchanged);
        }
        if current.is_some() && !dialogs.replace_vault().await {
            return Ok(VaultImport::Kept);
        }
        // Isi dan key vault yang lama tidak berlaku lagi.
        self.forget_os_key().await?;
        self.access().opened = None;
        let path = self.path.clone();
        spawn_blocking(move || write_atomic(&path, &java)).await??;
        log::info!("Vault versi Java diimpor");
        self.changed();
        Ok(VaultImport::Imported)
    }
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[tauri::command]
pub async fn vault_import(
    window: WebviewWindow,
    vault: State<'_, Arc<Vault>>,
    prompter: State<'_, NativePrompter>,
) -> Result<VaultImport, String> {
    let dialogs = prompter.for_window(&window);
    let imported = vault.import(&dialogs).await;
    imported.map_err(|error| format!("Vault versi Java gagal diimpor. {error}"))
}

/// Lihat [`Vault::owner`].
fn owner_in(profiles: &Profiles, host: Uuid, secret_type: SecretType) -> Uuid {
    let shared = matches!(
        secret_type,
        SecretType::LoginPassword | SecretType::SudoPassword
    );
    let user = profiles.find(host).and_then(|profile| profile.user_id);
    user.filter(|_| shared).unwrap_or(host)
}

/// Keadaan vault sekarang. `on_change` dipanggil setiap kali berubah, termasuk saat terkunci sendiri.
#[tauri::command(async)]
pub fn vault_state(vault: State<'_, Arc<Vault>>, on_change: Channel<VaultStatus>) -> VaultStatus {
    let channel = vault.on_change.lock();
    *channel.unwrap_or_else(PoisonError::into_inner) = Some(on_change);
    vault.status()
}

#[tauri::command]
pub async fn vault_lock(vault: State<'_, Arc<Vault>>) -> Result<(), String> {
    vault.lock().await;
    Ok(())
}

#[tauri::command]
pub async fn vault_unlock(
    window: WebviewWindow,
    vault: State<'_, Arc<Vault>>,
    prompter: State<'_, NativePrompter>,
) -> Result<(), String> {
    let opened = vault.unlock(&prompter.for_window(&window)).await;
    opened.map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn vault_remember(
    window: WebviewWindow,
    vault: State<'_, Arc<Vault>>,
    prompter: State<'_, NativePrompter>,
    remember: bool,
) -> Result<(), String> {
    let dialogs = prompter.for_window(&window);
    let changed = vault.remember(remember, &dialogs).await;
    changed.map_err(|error| error.to_string())
}

/// Jenis secret yang tersimpan untuk sebuah host. Isinya tidak pernah dikirim ke webview.
#[tauri::command]
pub async fn secret_list(
    vault: State<'_, Arc<Vault>>,
    host: Uuid,
) -> Result<Vec<SecretKind>, String> {
    let Some(file) = vault.file().await.map_err(|error| error.to_string())? else {
        return Ok(Vec::new());
    };
    let stored = |kind: &SecretKind| file.contains(host, kind.secret_type());
    Ok(SecretKind::ALL.into_iter().filter(stored).collect())
}

#[tauri::command]
pub async fn secret_store(
    window: WebviewWindow,
    vault: State<'_, Arc<Vault>>,
    profiles: State<'_, Arc<ProfileStore>>,
    prompter: State<'_, NativePrompter>,
    host: Uuid,
    kind: SecretKind,
) -> Result<(), String> {
    // Profil sementara hilang saat tab-nya ditutup, jadi secret-nya tidak boleh tertinggal di vault.
    if profiles.is_temporary(host) {
        return Err("Host quick connect tidak menyimpan secret".to_owned());
    }
    let label = label(&profiles, host, kind).await?;
    let dialogs = prompter.for_window(&window);
    let stored = vault.store(host, kind.secret_type(), &label, &dialogs);
    stored.await.map_err(|error| error.to_string())?;
    Ok(())
}

/// Mengisi secret di form host baru. `draft` adalah id sementara dari form itu. `false` kalau user membatalkan.
#[tauri::command]
pub async fn secret_draft(
    window: WebviewWindow,
    vault: State<'_, Arc<Vault>>,
    prompter: State<'_, NativePrompter>,
    draft: Uuid,
    kind: SecretKind,
) -> Result<bool, String> {
    let dialogs = prompter.for_window(&window);
    let filled = vault.fill_draft(draft, kind, &dialogs).await;
    filled.map_err(|error| error.to_string())
}

#[tauri::command]
pub fn secret_draft_discard(vault: State<'_, Arc<Vault>>, draft: Uuid, kind: Option<SecretKind>) {
    vault.discard_draft(draft, kind);
}

#[tauri::command]
pub async fn secret_remove(
    window: WebviewWindow,
    vault: State<'_, Arc<Vault>>,
    profiles: State<'_, Arc<ProfileStore>>,
    prompter: State<'_, NativePrompter>,
    host: Uuid,
    kind: SecretKind,
) -> Result<(), String> {
    let label = label(&profiles, host, kind).await?;
    if prompter.for_window(&window).remove_secret(&label).await {
        let removed = vault.remove(host, &[kind.secret_type()]).await;
        removed.map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Misalnya `password sudo Server Web (dev@web)`, untuk dialog dan pesan. `host` boleh juga id profil user.
pub async fn label(
    profiles: &Arc<ProfileStore>,
    host: Uuid,
    kind: SecretKind,
) -> Result<String, String> {
    let profiles = Arc::clone(profiles);
    let loaded = spawn_blocking(move || {
        let profiles = profiles.load_with_temporary()?;
        if let Some(user) = profiles.find_user(host) {
            return Ok(format!(
                "{} {} ({})",
                kind.label(),
                user.name,
                user.username
            ));
        }
        let host = profiles.get(host)?;
        let address = format!("{}@{}", host.username, host.host);
        Ok(format!("{} {} ({address})", kind.label(), host.name))
    });
    let label = loaded.await.map_err(|_| "Daftar host gagal dibaca")?;
    label.map_err(|error: ProfileError| error.to_string())
}

/// Percobaan pertama memakai secret dari vault. Kalau tidak ada, batal dibuka, atau ditolak server, user yang mengisi.
pub struct VaultPrompter<P> {
    pub vault: Arc<Vault>,
    pub manual: P,
}

impl<P: Prompter + VaultDialogs> VaultPrompter<P> {
    pub async fn stored(
        &self,
        target: &Target,
        secret_type: SecretType,
        label: &str,
    ) -> Option<Secret> {
        let address = target.address();
        let purpose = (texts::current().for_using)(label, &address);
        let found = self
            .vault
            .find(target.profile, secret_type, &purpose, &self.manual);
        match found.await {
            Ok(Found::Secret(secret)) => Some(secret),
            Ok(Found::Missing | Found::Cancelled) => None,
            Err(error) => {
                log::warn!("{address}: secret dari vault tidak bisa dipakai. {error}");
                None
            }
        }
    }
}

impl<P: Prompter + VaultDialogs> Prompter for VaultPrompter<P> {
    fn trust_new_host<'a>(&'a self, host_key: &'a HostKeyInfo) -> Answer<'a, bool> {
        self.manual.trust_new_host(host_key)
    }

    fn password<'a>(&'a self, target: &'a Target, attempt: u32) -> Answer<'a, Option<Secret>> {
        Box::pin(async move {
            if attempt == 1 {
                let label = texts::current().password_word;
                let stored = self.stored(target, SecretType::LoginPassword, label);
                if let Some(secret) = stored.await {
                    return Some(secret);
                }
            }
            self.manual.password(target, attempt).await
        })
    }

    fn key_passphrase<'a>(
        &'a self,
        target: &'a Target,
        key_file: &'a Path,
        attempt: u32,
    ) -> Answer<'a, Option<Secret>> {
        Box::pin(async move {
            if attempt == 1 {
                let label = texts::current().key_passphrase;
                let stored = self.stored(target, SecretType::KeyPassphrase, label);
                if let Some(secret) = stored.await {
                    return Some(secret);
                }
            }
            self.manual.key_passphrase(target, key_file, attempt).await
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use termul_ssh::AuthMethod;
    use uuid::uuid;

    use super::*;

    /// Vault palsu buatan kode versi Java.
    const JAVA: &[u8] =
        include_bytes!("../../../../crates/termul-vault/tests/fixtures/vault-java.bin");
    const MASTER: &str = "master-palsu-é";
    const STORED: Uuid = uuid!("0f8fad5b-d9cb-469f-a165-70867728950e");
    const OTHER: Uuid = uuid!("7c9e6679-7425-40de-944b-e07fc1f90ae7");

    /// Membalik byte-nya, cukup untuk membedakan blob dari key aslinya.
    struct FakeOs;

    impl KeyProtector for FakeOs {
        fn is_available(&self) -> bool {
            true
        }

        fn protect(&self, key: &Secret) -> Result<Vec<u8>, KeyProtectorError> {
            Ok(key.expose().iter().rev().copied().collect())
        }

        fn unprotect(&self, blob: &[u8]) -> Result<Secret, KeyProtectorError> {
            Ok(Secret::new(blob.iter().rev().copied().collect()))
        }

        fn blob_suffix(&self) -> &'static str {
            ".uji"
        }
    }

    /// User yang menjawab dialog master password sesuai urutan, lalu membatalkan.
    #[derive(Default)]
    struct User {
        masters: std::sync::Mutex<VecDeque<&'static str>>,
        replace: bool,
        asked: std::sync::Mutex<Vec<String>>,
    }

    impl User {
        fn ask(&self, what: String) {
            self.asked.lock().unwrap().push(what);
        }

        fn next_master(&self) -> Answer<'_, Option<Secret>> {
            let answer = self.masters.lock().unwrap().pop_front();
            Box::pin(async move { answer.map(|text| Secret::new(text.into())) })
        }

        fn manual(&self, what: String) -> Answer<'_, Option<Secret>> {
            self.ask(what);
            Box::pin(async { Some(Secret::new(b"manual".to_vec())) })
        }
    }

    impl VaultDialogs for User {
        fn master_password<'a>(
            &'a self,
            purpose: &'a str,
            attempt: u32,
        ) -> Answer<'a, Option<Secret>> {
            self.ask(format!("master {attempt}: {purpose}"));
            self.next_master()
        }

        fn replace_vault(&self) -> Answer<'_, bool> {
            self.ask("ganti".into());
            Box::pin(async { self.replace })
        }

        fn create_vault(&self) -> Answer<'_, bool> {
            self.ask("buat".into());
            Box::pin(async { true })
        }

        fn new_master_password(&self, problem: Option<String>) -> Answer<'_, Option<Secret>> {
            self.ask(format!("baru: {}", problem.unwrap_or_default()));
            self.next_master()
        }

        fn repeat_master_password(&self) -> Answer<'_, Option<Secret>> {
            self.next_master()
        }

        fn new_secret<'a>(&'a self, label: &'a str) -> Answer<'a, Option<Secret>> {
            self.manual(format!("secret: {label}"))
        }

        fn remove_secret<'a>(&'a self, _: &'a str) -> Answer<'a, bool> {
            Box::pin(async { true })
        }
    }

    impl Prompter for User {
        fn trust_new_host<'a>(&'a self, _: &'a HostKeyInfo) -> Answer<'a, bool> {
            Box::pin(async { false })
        }

        fn password<'a>(&'a self, _: &'a Target, attempt: u32) -> Answer<'a, Option<Secret>> {
            self.manual(format!("password {attempt}"))
        }

        fn key_passphrase<'a>(
            &'a self,
            _: &'a Target,
            _: &'a Path,
            attempt: u32,
        ) -> Answer<'a, Option<Secret>> {
            self.manual(format!("passphrase {attempt}"))
        }
    }

    struct Fixture {
        dir: tempfile::TempDir,
        prompter: VaultPrompter<User>,
    }

    impl Fixture {
        fn new(masters: &[&'static str], idle_lock: Duration) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let paths = AppPaths::under_root(dir.path());
            let profiles = Arc::new(ProfileStore::new(paths.profiles_file()));
            let mut vault = Vault::new(&paths, Arc::new(FakeOs), profiles);
            vault.idle_lock = idle_lock;
            fs::create_dir(dir.path().join("java")).unwrap();
            let manual = User {
                masters: std::sync::Mutex::new(masters.iter().copied().collect()),
                ..User::default()
            };
            let vault = Arc::new(vault);
            Self {
                dir,
                prompter: VaultPrompter { vault, manual },
            }
        }

        async fn imported(masters: &[&'static str], idle_lock: Duration) -> Self {
            let fixture = Self::new(masters, idle_lock);
            fs::write(&fixture.prompter.vault.java_path, JAVA).unwrap();
            assert_eq!(fixture.import().await.unwrap(), VaultImport::Imported);
            fixture
        }

        async fn import(&self) -> Result<VaultImport, Error> {
            self.prompter.vault.import(&self.prompter.manual).await
        }

        async fn password(&self, profile: Uuid, attempt: u32) -> Vec<u8> {
            let answer = self.prompter.password(&target(profile), attempt).await;
            answer.unwrap().expose().to_vec()
        }

        async fn passphrase(&self, profile: Uuid) -> Vec<u8> {
            let target = target(profile);
            let answer = self.prompter.key_passphrase(&target, Path::new("key"), 1);
            answer.await.unwrap().expose().to_vec()
        }

        async fn store(&self, profile: Uuid, secret_type: SecretType) {
            let VaultPrompter { vault, manual } = &self.prompter;
            let stored = vault.store(profile, secret_type, "uji", manual);
            assert!(stored.await.unwrap());
        }

        async fn remember(&self, remember: bool) {
            let VaultPrompter { vault, manual } = &self.prompter;
            vault.remember(remember, manual).await.unwrap();
        }

        fn asked(&self) -> Vec<String> {
            std::mem::take(&mut self.prompter.manual.asked.lock().unwrap())
        }
    }

    fn target(profile: Uuid) -> Target {
        Target {
            profile,
            host: "h".into(),
            port: 22,
            username: "dev".into(),
            auth: AuthMethod::Password,
            jump: None,
        }
    }

    #[tokio::test]
    async fn percobaan_pertama_dari_vault_dan_master_password_cukup_sekali() {
        let fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;

        assert_eq!(fixture.password(STORED, 1).await, b"login-palsu");
        assert_eq!(fixture.passphrase(STORED).await, b"passphrase palsu");
        assert_eq!(fixture.asked(), ["master 1: memakai password dev@h"]);

        // Yang ditolak server tidak dikirim lagi.
        assert_eq!(fixture.password(STORED, 2).await, b"manual");
        assert_eq!(fixture.asked(), ["password 2"]);
    }

    #[tokio::test]
    async fn secret_yang_tidak_tersimpan_tidak_membuka_vault() {
        let fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;

        assert_eq!(fixture.password(OTHER, 1).await, b"manual");
        assert_eq!(fixture.passphrase(OTHER).await, b"manual");

        assert_eq!(fixture.asked(), ["password 1", "passphrase 1"]);
    }

    #[tokio::test]
    async fn host_memakai_password_login_dan_sudo_profil_user() {
        let fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;
        let VaultPrompter { vault, manual } = &fixture.prompter;
        // STORED di sini adalah profil user; OTHER host yang memakainya.
        let user = serde_json::from_value(serde_json::json!({
            "id": STORED, "name": "Deploy", "username": "dev"
        }));
        let host = serde_json::from_value(serde_json::json!({
            "id": OTHER, "name": "web", "host": "h", "port": 22, "username": "", "userId": STORED
        }));
        let saved = vault.profiles.update(|profiles| {
            profiles.save_user(user.unwrap())?;
            profiles.save(host.unwrap())
        });
        saved.unwrap();

        assert_eq!(fixture.password(OTHER, 1).await, b"login-palsu");
        assert_eq!(fixture.asked(), ["master 1: memakai password dev@h"]);
        // Passphrase dan password root tetap milik host.
        assert_eq!(fixture.passphrase(OTHER).await, b"manual");
        assert_eq!(fixture.asked(), ["passphrase 1"]);

        // Password lama milik host tidak dipakai selama host itu memakai profil user.
        fixture.store(OTHER, SecretType::SudoPassword).await;
        vault
            .remove(STORED, &[SecretType::SudoPassword])
            .await
            .unwrap();
        let sudo = vault.find(OTHER, SecretType::SudoPassword, "uji", manual);
        assert!(matches!(sudo.await, Ok(Found::Missing)));
    }

    #[tokio::test]
    async fn pilihan_inject_berisi_password_host_lalu_profil_user() {
        let fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;
        let vault = &fixture.prompter.vault;
        let choices = async |host, prompt| {
            let choices = vault.inject_choices(host, prompt).await.unwrap();
            let named = |choice: InjectChoice| (choice.user.map(|user| user.name), choice.kind);
            choices.into_iter().map(named).collect::<Vec<_>>()
        };
        let deploy = || Some("Deploy".to_owned());
        let add = |id: Uuid, user: Option<Uuid>| {
            let host = serde_json::from_value(serde_json::json!({
                "id": id, "name": "web", "host": "h", "port": 22, "username": "dev", "userId": user
            }));
            vault
                .profiles
                .update(|profiles| profiles.save(host.unwrap()))
                .unwrap();
        };
        // STORED adalah profil user; OTHER host yang belum memakainya.
        let user = serde_json::from_value(serde_json::json!({
            "id": STORED, "name": "Deploy", "username": "dev"
        }));
        let saved = vault
            .profiles
            .update(|profiles| profiles.save_user(user.unwrap()));
        saved.unwrap();
        add(OTHER, None);

        let from_user = [(deploy(), SecretKind::Sudo), (deploy(), SecretKind::Login)];
        assert_eq!(choices(OTHER, SecretKind::Sudo).await, from_user);
        assert_eq!(
            choices(OTHER, SecretKind::Root).await,
            [(None, SecretKind::Root), (deploy(), SecretKind::Login)]
        );
        // Hanya menampilkan daftar, jadi vault tetap terkunci.
        assert!(fixture.asked().is_empty());

        fixture.store(OTHER, SecretType::SudoPassword).await;
        let mut both = vec![(None, SecretKind::Sudo)];
        both.extend(from_user);
        assert_eq!(choices(OTHER, SecretKind::Sudo).await, both);

        // Setelah dipakai host-nya, password profil user itu hanya muncul sekali.
        add(OTHER, Some(STORED));
        assert_eq!(
            choices(OTHER, SecretKind::Sudo).await,
            [(None, SecretKind::Sudo), (None, SecretKind::Login)]
        );
        assert!(vault.is_user(STORED).await.unwrap());
        assert!(!vault.is_user(OTHER).await.unwrap());
    }

    #[tokio::test]
    async fn master_password_salah_ditanya_lagi_dan_batal_berarti_isi_sendiri() {
        let fixture = Fixture::imported(&["salah"], IDLE_LOCK).await;

        assert_eq!(fixture.password(STORED, 1).await, b"manual");

        assert_eq!(
            fixture.asked(),
            [
                "master 1: memakai password dev@h",
                "master 2: memakai password dev@h",
                "password 1"
            ]
        );
        assert!(fixture.prompter.vault.access().opened.is_none());
    }

    #[tokio::test]
    async fn vault_terkunci_sendiri_setelah_lama_tidak_dipakai() {
        let fixture = Fixture::imported(&[MASTER], Duration::from_millis(300)).await;
        fixture.password(STORED, 1).await;
        // Mutex dibaca langsung, supaya yang diuji timernya dan bukan pemeriksaan di `access()`.
        let is_open = || {
            fixture
                .prompter
                .vault
                .access
                .lock()
                .unwrap()
                .opened
                .is_some()
        };
        assert!(is_open());

        tokio::time::sleep(Duration::from_millis(900)).await;

        assert!(!is_open());
    }

    #[tokio::test]
    async fn vault_rusak_tidak_menghalangi_login_manual() {
        let fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;
        fs::write(&fixture.prompter.vault.path, b"rusak").unwrap();

        assert_eq!(fixture.password(STORED, 1).await, b"manual");
        assert_eq!(fixture.asked(), ["password 1"]);
    }

    #[tokio::test]
    async fn impor_hanya_menyalin_vault_dan_tidak_mengubah_folder_java() {
        let fixture = Fixture::new(&[], IDLE_LOCK);
        assert_eq!(fixture.import().await.unwrap(), VaultImport::Missing);
        let java = fixture.dir.path().join("java");
        fs::write(java.join("vault.bin"), JAVA).unwrap();
        fs::write(java.join("vault.bin.dpapi"), b"blob").unwrap();

        assert_eq!(fixture.import().await.unwrap(), VaultImport::Imported);
        assert_eq!(fixture.import().await.unwrap(), VaultImport::Unchanged);

        assert_eq!(fs::read(java.join("vault.bin")).unwrap(), JAVA);
        assert_eq!(fs::read_dir(&java).unwrap().count(), 2);
        let own = fixture.prompter.vault.path.parent().unwrap();
        assert_eq!(fs::read_dir(own).unwrap().count(), 1);
        assert!(fixture.asked().is_empty());
    }

    #[tokio::test]
    async fn vault_yang_berbeda_hanya_diganti_setelah_konfirmasi() {
        let mut fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;
        fixture.password(STORED, 1).await;
        fixture.asked();
        let mut changed = JAVA.to_vec();
        *changed.last_mut().unwrap() ^= 1;
        fs::write(&fixture.prompter.vault.java_path, &changed).unwrap();

        assert_eq!(fixture.import().await.unwrap(), VaultImport::Kept);
        assert_eq!(fs::read(&fixture.prompter.vault.path).unwrap(), JAVA);
        assert!(fixture.prompter.vault.access().opened.is_some());

        fixture.prompter.manual.replace = true;
        assert_eq!(fixture.import().await.unwrap(), VaultImport::Imported);
        assert_eq!(fs::read(&fixture.prompter.vault.path).unwrap(), changed);
        assert!(fixture.prompter.vault.access().opened.is_none());
        assert_eq!(fixture.asked(), ["ganti", "ganti"]);
    }

    #[tokio::test]
    async fn file_java_yang_bukan_vault_tidak_menggantikan_apa_pun() {
        let mut fixture = Fixture::imported(&[], IDLE_LOCK).await;
        fixture.prompter.manual.replace = true;
        fs::write(&fixture.prompter.vault.java_path, &JAVA[..100]).unwrap();

        assert!(fixture.import().await.is_err());

        assert_eq!(fs::read(&fixture.prompter.vault.path).unwrap(), JAVA);
    }

    #[tokio::test]
    async fn secret_baru_langsung_dipakai_dan_tetap_ada_setelah_dibuka_ulang() {
        let fixture = Fixture::imported(&[MASTER, MASTER], IDLE_LOCK).await;

        fixture.store(OTHER, SecretType::LoginPassword).await;
        assert_eq!(fixture.password(OTHER, 1).await, b"manual");
        assert_eq!(
            fixture.asked(),
            ["secret: uji", "master 1: menyimpan uji"],
            "password-nya dari vault, bukan ditanyakan lagi"
        );

        fixture.prompter.vault.access().opened = None;
        assert_eq!(fixture.password(OTHER, 1).await, b"manual");
        assert_eq!(fixture.password(STORED, 1).await, b"login-palsu");
        assert_eq!(fixture.asked(), ["master 1: memakai password dev@h"]);
        let java = fixture.dir.path().join("java").join("vault.bin");
        assert_eq!(fs::read(java).unwrap(), JAVA);
    }

    #[tokio::test]
    async fn isian_host_baru_tersimpan_sekaligus_setelah_host_disimpan() {
        let fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;
        let VaultPrompter { vault, manual } = &fixture.prompter;
        let (draft, host) = (Uuid::from_u128(1), Uuid::from_u128(2));

        for kind in [SecretKind::Login, SecretKind::Sudo, SecretKind::Root] {
            assert!(vault.fill_draft(draft, kind, manual).await.unwrap());
        }
        vault.discard_draft(draft, Some(SecretKind::Root));
        assert_eq!(
            fs::read(&vault.path).unwrap(),
            JAVA,
            "belum ada yang ditulis"
        );
        fixture.asked();

        assert!(vault.store_draft(draft, host, "Web", manual).await.unwrap());

        assert_eq!(fixture.asked(), ["master 1: menyimpan password Web"]);
        let file = VaultFile::parse(&fs::read(&vault.path).unwrap()).unwrap();
        let stored = SecretType::ALL.map(|secret_type| file.contains(host, secret_type));
        assert_eq!(stored.iter().filter(|stored| **stored).count(), 2);
        assert!(file.contains(host, SecretType::LoginPassword));
        assert!(file.contains(host, SecretType::SudoPassword));
        assert!(vault.drafts().is_empty());
    }

    #[tokio::test]
    async fn isian_form_yang_ditutup_tidak_pindah_ke_host_lain() {
        let fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;
        let VaultPrompter { vault, manual } = &fixture.prompter;
        let (old, new, host) = (Uuid::from_u128(1), Uuid::from_u128(2), OTHER);
        let fill = |draft, kind| vault.fill_draft(draft, kind, manual);

        fill(old, SecretKind::Login).await.unwrap();
        assert!(vault.store_draft(new, host, "Web", manual).await.unwrap());
        fill(new, SecretKind::Sudo).await.unwrap();
        vault.discard_draft(old, None);
        assert!(vault.store_draft(new, host, "Web", manual).await.unwrap());

        let file = vault.file().await.unwrap().unwrap();
        assert!(!file.contains(host, SecretType::LoginPassword));
        assert!(file.contains(host, SecretType::SudoPassword));

        fill(new, SecretKind::Login).await.unwrap();
        vault.discard_draft(new, None);
        assert!(vault.drafts().is_empty());
    }

    #[tokio::test]
    async fn profil_user_baru_tidak_membuang_isian_host_baru_di_bawahnya() {
        let fixture = Fixture::imported(&[], IDLE_LOCK).await;
        let VaultPrompter { vault, manual } = &fixture.prompter;
        let ids = [1, 2, 3].map(Uuid::from_u128);
        let filled = || {
            vault
                .drafts()
                .iter()
                .map(|draft| draft.id)
                .collect::<Vec<_>>()
        };

        for id in &ids[..2] {
            let filling = vault.fill_draft(*id, SecretKind::Login, manual);
            assert!(filling.await.unwrap());
        }
        assert_eq!(filled(), ids[..2]);

        let filling = vault.fill_draft(ids[2], SecretKind::Login, manual);
        assert!(filling.await.unwrap());
        assert_eq!(filled(), ids[1..], "jumlahnya tetap dibatasi");
    }

    #[tokio::test]
    async fn batal_membuka_vault_membuang_isian_host_baru() {
        let fixture = Fixture::imported(&[], IDLE_LOCK).await;
        let VaultPrompter { vault, manual } = &fixture.prompter;
        let filled = vault.fill_draft(OTHER, SecretKind::Login, manual).await;
        assert!(filled.unwrap());

        assert!(
            !vault
                .store_draft(OTHER, OTHER, "Web", manual)
                .await
                .unwrap()
        );

        assert!(vault.drafts().is_empty());
        assert_eq!(fs::read(&vault.path).unwrap(), JAVA);
    }

    #[tokio::test]
    async fn vault_dibuat_saat_secret_pertama_disimpan() {
        let masters = [
            "pendek",
            "pendek",
            "satu-dua-tiga",
            "beda",
            "kata sandi",
            "kata sandi",
        ];
        let fixture = Fixture::new(&masters, IDLE_LOCK);

        fixture.store(STORED, SecretType::SudoPassword).await;

        assert_eq!(
            fixture.asked(),
            [
                "secret: uji",
                "buat",
                "baru: ",
                "baru: Master password minimal 8 karakter.",
                "baru: Kedua isian tidak sama.",
            ]
        );
        let file = VaultFile::parse(&fs::read(&fixture.prompter.vault.path).unwrap()).unwrap();
        assert!(file.contains(STORED, SecretType::SudoPassword));
        assert!(file.unlock(&Secret::new(b"kata sandi".to_vec())).is_ok());
    }

    #[tokio::test]
    async fn secret_host_yang_dihapus_ikut_hilang_tanpa_membuka_vault() {
        let fixture = Fixture::imported(&[], IDLE_LOCK).await;
        let vault = &fixture.prompter.vault;

        vault.forget_profile(STORED).await.unwrap();

        let file = vault.file().await.unwrap().unwrap();
        let left: Vec<_> = file.entries().collect();
        assert_eq!(left, [(OTHER, SecretType::RootPassword)]);
        assert!(fixture.asked().is_empty());
    }

    #[tokio::test]
    async fn ingat_di_pc_ini_membuka_vault_tanpa_master_password() {
        let fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;
        fixture.remember(true).await;
        fixture.asked();

        // Seperti terkunci otomatis atau aplikasi dibuka ulang.
        fixture.prompter.vault.access().opened = None;
        assert_eq!(fixture.password(STORED, 1).await, b"login-palsu");
        assert!(fixture.asked().is_empty());

        fixture.remember(false).await;
        fixture.prompter.vault.access().opened = None;
        fixture.password(STORED, 1).await;
        assert_eq!(fixture.asked()[0], "master 1: memakai password dev@h");
    }

    #[tokio::test]
    async fn kunci_manual_tidak_dibuka_key_os_sampai_user_memintanya() {
        let fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;
        let vault = &fixture.prompter.vault;
        fixture.remember(true).await;
        vault.lock().await;
        fixture.asked();

        assert_eq!(fixture.password(STORED, 1).await, b"manual");
        assert_eq!(
            fixture.asked(),
            ["master 1: memakai password dev@h", "password 1"]
        );
        assert!(vault.status().locked_by_user);

        vault.unlock(&fixture.prompter.manual).await.unwrap();
        assert_eq!(fixture.password(STORED, 1).await, b"login-palsu");
        assert!(fixture.asked().is_empty());
        assert!(!vault.status().locked_by_user);
    }

    #[tokio::test]
    async fn key_os_milik_vault_lain_tidak_dipakai() {
        let fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;
        fs::write(fixture.prompter.vault.os_key_path(), [7; 32]).unwrap();

        assert_eq!(fixture.password(STORED, 1).await, b"login-palsu");

        assert_eq!(fixture.asked(), ["master 1: memakai password dev@h"]);
    }

    #[tokio::test]
    async fn impor_vault_lain_mematikan_ingat_di_pc_ini() {
        let mut fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;
        fixture.remember(true).await;
        fixture.store(OTHER, SecretType::SudoPassword).await;
        fixture.prompter.manual.replace = true;

        assert_eq!(fixture.import().await.unwrap(), VaultImport::Imported);

        assert!(!fixture.prompter.vault.status().remembered);
    }
}
