//! Tab FTP/FTPS: hanya panel file (ADR 0018). Sertifikat FTPS diperiksa, dan kalau perlu ditanyakan ke user, sebelum
//! password diminta. Password dari vault atau dialog native, sama seperti login SSH.

use std::sync::Arc;

use tauri::{State, WebviewWindow};
use termul_core::profile::{HostProfile, ProfileError, ProfileStore, Protocol};
use termul_sftp::ftp::{CertsError, ConnectError, Ftp, FtpTarget, KnownCerts, Security};
use termul_ssh::{AuthMethod, Prompter, Target};
use tokio::sync::{mpsc, oneshot};
use tokio::task::spawn_blocking;
use uuid::Uuid;

use crate::prompts::NativePrompter;
use crate::sftp::{Files, FtpLogin};
use crate::ssh::Input;
use crate::vault::VaultPrompter;

/// Sama dengan login SSH.
const MAX_ATTEMPTS: u32 = 3;

/// Host FTP dari profil.
pub(crate) struct FtpHost {
    pub target: FtpTarget,
    /// Untuk mencari password di vault dan menamai dialog password.
    pub login: Target,
    pub directory: Option<String>,
}

impl FtpHost {
    pub(crate) fn of(profile: &HostProfile) -> Self {
        let security = match profile.protocol {
            Protocol::Ftps => Security::Explicit,
            Protocol::FtpsImplicit => Security::Implicit,
            Protocol::Ftp | Protocol::Ssh => Security::None,
        };
        Self {
            target: FtpTarget {
                host: profile.host.clone(),
                port: profile.port,
                username: profile.username.clone(),
                security,
            },
            login: Target {
                profile: profile.id,
                host: profile.host.clone(),
                port: profile.port,
                username: profile.username.clone(),
                auth: AuthMethod::Password,
                jump: None,
            },
            directory: profile.initial_directory.clone(),
        }
    }
}

/// Pesannya untuk user.
#[derive(Debug, thiserror::Error)]
pub(crate) enum FtpEnd {
    #[error("Dibatalkan")]
    Cancelled,
    #[error(transparent)]
    Connect(#[from] ConnectError),
    #[error(transparent)]
    Certs(#[from] CertsError),
}

impl FtpEnd {
    /// Sertifikat yang berubah: notifikasinya tidak boleh hilang sendiri.
    pub(crate) fn is_security(&self) -> bool {
        matches!(self, Self::Connect(ConnectError::ChangedCertificate { .. }))
    }
}

/// Menyambung, lalu menunggu tab ditutup. `connected` dipanggil sekali setelah login berhasil.
pub(crate) async fn run(
    host: FtpHost,
    files: &Files,
    certs: &Arc<KnownCerts>,
    prompter: &VaultPrompter<NativePrompter>,
    mut input: mpsc::Receiver<Input>,
    closed: oneshot::Receiver<()>,
    connected: impl FnOnce(),
) -> Result<(), FtpEnd> {
    let address = host.target.address();
    log::info!("{address}: menyambung");
    let opened = tokio::select! {
        opened = login(&host, certs, prompter) => opened?,
        () = until_closed(&mut input) => return Err(FtpEnd::Cancelled),
    };
    let (ftp, password, known) = opened;
    let login = FtpLogin {
        target: host.target,
        password,
        known,
        pinned: ftp.certificate().map(str::to_owned),
    };
    files
        .connected_ftp(login, ftp, address.clone(), host.directory)
        .await;
    log::info!("{address}: tersambung");
    connected();
    tokio::select! {
        () = until_closed(&mut input) => {}
        _ = closed => {}
    }
    files.close().await;
    Ok(())
}

async fn login(
    host: &FtpHost,
    certs: &Arc<KnownCerts>,
    prompter: &VaultPrompter<NativePrompter>,
) -> Result<(Ftp, termul_core::Secret, Option<String>), FtpEnd> {
    let (name, port) = (host.target.host.clone(), host.target.port);
    let mut attempt = 1;
    loop {
        let known = {
            let (certs, name) = (Arc::clone(certs), name.clone());
            spawn_blocking(move || certs.find(&name, port))
                .await
                .map_err(|_| FtpEnd::Cancelled)??
        };
        let pending = match Ftp::open(&host.target, known.clone(), None).await {
            Ok(pending) => pending,
            Err(ConnectError::UnknownCertificate(certificate)) => {
                if !prompter.manual.trust_certificate(&certificate).await {
                    return Err(FtpEnd::Cancelled);
                }
                let certs = Arc::clone(certs);
                let saved = spawn_blocking(move || {
                    let fingerprint = &certificate.fingerprint;
                    certs.trust(&certificate.host, certificate.port, fingerprint)
                });
                saved.await.map_err(|_| FtpEnd::Cancelled)??;
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        let password = prompter.password(&host.login, attempt).await;
        let password = password.ok_or(FtpEnd::Cancelled)?;
        match pending.login(&password).await {
            Ok(ftp) => return Ok((ftp, password, known)),
            Err(ConnectError::LoginRejected { .. }) if attempt < MAX_ATTEMPTS => attempt += 1,
            Err(error) => return Err(error.into()),
        }
    }
}

/// "Lupakan sertifikat FTPS": sesudahnya, sertifikat server ini ditanyakan lagi seperti server baru. Untuk sertifikat yang
/// memang diganti admin server. `false` kalau dibatalkan atau tidak ada yang tercatat.
#[tauri::command]
pub async fn ftps_forget(
    window: WebviewWindow,
    profiles: State<'_, Arc<ProfileStore>>,
    certs: State<'_, Arc<KnownCerts>>,
    prompter: State<'_, NativePrompter>,
    id: Uuid,
) -> Result<bool, String> {
    let (profiles, certs) = (Arc::clone(&profiles), Arc::clone(&certs));
    let found = spawn_blocking(move || {
        let profiles = profiles.load()?;
        let host = profiles.get(id)?;
        Ok::<_, ProfileError>((host.host.clone(), host.port))
    });
    let (host, port) = found
        .await
        .map_err(|_| "Daftar host gagal dibaca")?
        .map_err(|error| error.to_string())?;
    let known = {
        let (certs, host) = (Arc::clone(&certs), host.clone());
        spawn_blocking(move || certs.find(&host, port)).await
    };
    let known = known.map_err(|_| "Daftar sertifikat gagal dibaca")?;
    let Some(fingerprint) = known.map_err(|error| error.to_string())? else {
        return Ok(false);
    };
    let message = format!(
        "Lupakan sertifikat FTPS {host}:{port}?\n\n{fingerprint}\n\nSambungan berikutnya akan menanyakan sertifikat server \
         ini lagi. Lakukan hanya kalau admin server memang menggantinya."
    );
    if !prompter.for_window(&window).forget_host_keys(message).await {
        return Ok(false);
    }
    let forgotten = spawn_blocking(move || certs.forget(&host, port)).await;
    let forgotten = forgotten.map_err(|_| "Daftar sertifikat gagal disimpan")?;
    let forgotten = forgotten.map_err(|error| error.to_string())?;
    if forgotten {
        log::info!("Sertifikat FTPS dilupakan: {fingerprint}");
    }
    Ok(forgotten)
}

/// Selesai saat tab ditutup. Ketikan diabaikan: tab FTP tidak punya terminal.
async fn until_closed(input: &mut mpsc::Receiver<Input>) {
    while input.recv().await.is_some() {}
}
