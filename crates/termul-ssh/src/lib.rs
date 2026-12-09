//! Koneksi SSH, auth, `known_hosts`, dan jump host. `russh` hanya dipakai di crate ini.

mod auth;
mod connection;
pub mod host_key;
mod keepalive;
mod known_hosts;
mod login_test;

pub use connection::{
    Connection, ExecOutput, MAX_EXEC_OUTPUT, ShellEvent, ShellInput, ShellOutput, connect,
};
pub use known_hosts::{KnownHost, KnownHosts, KnownHostsError, KnownHostsImport};
pub use login_test::{LoginTest, Outcome, Reached, test_login};

use std::path::{Path, PathBuf};
use std::pin::Pin;

use host_key::{HostKeyInfo, HostKeyRejection};
use termul_core::Secret;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthMethod {
    /// Satu file private key.
    Key(PathBuf),
    Password,
    /// Pilihan `AGENT` versi Java: key default di `~/.ssh`, lalu password.
    DefaultKeys,
}

/// Server tujuan. `jump` adalah server perantara, yang boleh punya perantara lagi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Profil asalnya, untuk mencari secret yang tersimpan.
    pub profile: Uuid,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth: AuthMethod,
    pub jump: Option<Box<Self>>,
}

impl Target {
    /// `user@host`, ditambah port kalau bukan 22.
    pub fn address(&self) -> String {
        let port = match self.port {
            22 => String::new(),
            port => format!(":{port}"),
        };
        format!("{}@{}{port}", self.username, self.host)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PtySize {
    pub columns: u32,
    pub rows: u32,
}

pub type Answer<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Pertanyaan ke user selama connect. Jawaban `None` berarti user membatalkan.
///
/// `attempt` mulai dari 1. Lebih dari 1 berarti jawaban sebelumnya ditolak, atau server meminta jawaban tambahan.
pub trait Prompter: Send + Sync {
    /// Host belum dikenal (TOFU). `true` kalau user memercayai fingerprint-nya.
    fn trust_new_host<'a>(&'a self, host_key: &'a HostKeyInfo) -> Answer<'a, bool>;

    /// Host key server ini cocok dengan `known_hosts`, dan login akan dimulai. Juga dipanggil untuk setiap jump host.
    fn host_verified(&self, _target: &Target) {}

    fn password<'a>(&'a self, target: &'a Target, attempt: u32) -> Answer<'a, Option<Secret>>;

    fn key_passphrase<'a>(
        &'a self,
        target: &'a Target,
        key_file: &'a Path,
        attempt: u32,
    ) -> Answer<'a, Option<Secret>>;
}

/// Pesannya untuk user. Tidak pernah memuat secret maupun teks dari server.
#[derive(Debug, thiserror::Error)]
pub enum SshError {
    #[error("Tidak bisa tersambung ke {address}: {reason}")]
    Unreachable { address: String, reason: String },
    #[error("{address} tidak merespons")]
    TimedOut { address: String },
    #[error(transparent)]
    HostKey(#[from] HostKeyRejection),
    #[error(transparent)]
    KnownHosts(#[from] KnownHostsError),
    #[error("Private key {} tidak bisa dipakai: {reason}", path.display())]
    KeyFile { path: PathBuf, reason: &'static str },
    #[error("Login ke {address} ditolak")]
    AuthFailed { address: String },
    #[error("{address} meminta jawaban selain password, yang belum didukung")]
    UnsupportedPrompt { address: String },
    #[error("Dibatalkan")]
    Cancelled,
    #[error("Jump host {jump} tidak bisa menjangkau {address}. Pastikan TCP forwarding diizinkan")]
    JumpFailed { jump: String, address: String },
    #[error("Rantai jump host terlalu panjang")]
    TooManyJumps,
    #[error("Server menolak membuka terminal")]
    ShellRefused,
    #[error(
        "Server menolak membuka SFTP. Mungkin SFTP-nya dimatikan, atau jumlah channel per koneksi dibatasi (MaxSessions)"
    )]
    SftpRefused,
    #[error("Koneksi terputus")]
    Disconnected,
    #[error("Server menolak menjalankan perintah")]
    ExecRefused,
    #[error("Perintah di server tidak selesai tepat waktu")]
    ExecTimedOut,
}
