use std::borrow::Cow;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use russh::client::{self, Handle, Msg};
use russh::keys::{Algorithm, PublicKey, PublicKeyOrCertificate};
use russh::{ChannelMsg, ChannelReadHalf, ChannelWriteHalf, Disconnect, Preferred, SshId};
use termul_core::Secret;
use termul_core::os::{OS_RELEASE_COMMAND, OsInfo};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::task::spawn_blocking;
use tokio::time::{MissedTickBehavior, interval, timeout};

use crate::host_key::{HostKeyInfo, HostKeyRejection};
use crate::keepalive::{self, KeepAlive};
use crate::known_hosts::Lookup;
use crate::{KnownHosts, KnownHostsError, Prompter, PtySize, SshError, Target, auth};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const CHANNEL_TIMEOUT: Duration = Duration::from_secs(15);
/// Seberapa sering [`Connection::closed`] memeriksa koneksinya.
const CLOSED_CHECK: Duration = Duration::from_millis(500);
/// Membersihkan koneksi yang macet sebelum login, saat keep-alive (`keepalive.rs`) belum berjalan. Lebih lama daripada batas login
/// OpenSSH (2 menit), jadi tidak memotong user yang sedang mengetik password.
const INACTIVITY_TIMEOUT: Duration = Duration::from_secs(180);
const MAX_JUMPS: usize = 4;
const TERM: &str = "xterm-256color";

/// Output yang masih tampil setelah Ctrl+C paling banyak sebesar window ditambah antrean ini (paket SSH maksimal
/// 32 KB), jadi keduanya lebih kecil daripada default `russh`.
const WINDOW_SIZE: u32 = 1024 * 1024;
const CHANNEL_QUEUE: usize = 8;

/// Koneksi yang sudah login. Men-drop nilai ini beserta semua shell-nya memutus koneksi.
pub struct Connection {
    handle: Arc<Handle<Client>>,
    /// Berhenti bersama koneksi ini.
    _keepalive: KeepAlive,
    /// Koneksi ini lewat di dalam koneksi jump host, jadi jump host harus hidup selama koneksi ini ada.
    jump: Option<Box<Self>>,
}

/// Menyambung dan login, termasuk ke semua jump host. Men-drop future ini membatalkannya.
pub async fn connect(
    target: &Target,
    known_hosts: &Arc<KnownHosts>,
    prompter: &dyn Prompter,
) -> Result<Connection, SshError> {
    let mut jumps = Vec::new();
    let mut next = target.jump.as_deref();
    while let Some(jump) = next {
        if jumps.len() == MAX_JUMPS {
            return Err(SshError::TooManyJumps);
        }
        jumps.push(jump);
        next = jump.jump.as_deref();
    }
    // Yang paling jauh dari tujuan disambung lebih dulu.
    let mut via = None;
    for jump in jumps.into_iter().rev() {
        via = Some(connect_hop(jump, via, known_hosts, prompter).await?);
    }
    connect_hop(target, via, known_hosts, prompter).await
}

async fn connect_hop(
    target: &Target,
    jump: Option<Connection>,
    known_hosts: &Arc<KnownHosts>,
    prompter: &dyn Prompter,
) -> Result<Connection, SshError> {
    let mut handle = match handshake(target, jump.as_ref(), known_hosts).await {
        // Koneksi pertama sudah ditutup selama user membaca fingerprint. Koneksi kedua harus mengirim key yang persis
        // sama dengan yang baru disetujui.
        Err(HandshakeError::NewHost(key)) => {
            let info = HostKeyInfo::new(&target.host, target.port, &key);
            if !prompter.trust_new_host(&info).await {
                return Err(HostKeyRejection::RejectedByUser(info).into());
            }
            let (store, host, port) = (Arc::clone(known_hosts), target.host.clone(), target.port);
            blocking(move || store.add(&host, port, &key))
                .await
                .map_err(KnownHostsError::Write)??;
            handshake(target, jump.as_ref(), known_hosts).await
        }
        result => result,
    }
    .map_err(|error| error.into_ssh_error(target))?;

    prompter.host_verified(target);
    auth::authenticate(&mut handle, target, prompter).await?;
    let handle = Arc::new(handle);
    Ok(Connection {
        _keepalive: keepalive::start(Arc::clone(&handle)),
        handle,
        jump: jump.map(Box::new),
    })
}

async fn handshake(
    target: &Target,
    jump: Option<&Connection>,
    known_hosts: &Arc<KnownHosts>,
) -> Result<Handle<Client>, HandshakeError> {
    let (store, host, port) = (Arc::clone(known_hosts), target.host.clone(), target.port);
    let known = blocking(move || store.algorithms(&host, port)).await??;
    let config = Arc::new(client::Config {
        client_id: SshId::Standard(Cow::Borrowed("SSH-2.0-TermUL")),
        window_size: WINDOW_SIZE,
        channel_buffer_size: CHANNEL_QUEUE,
        // Diganti `keepalive@termul` setelah login (`keepalive.rs`).
        keepalive_interval: None,
        inactivity_timeout: Some(INACTIVITY_TIMEOUT),
        preferred: Preferred {
            key: Cow::Owned(known_first(&known)),
            ..Preferred::DEFAULT
        },
        ..client::Config::default()
    });
    let client = Client {
        host: target.host.clone(),
        port: target.port,
        known_hosts: Arc::clone(known_hosts),
    };

    let connecting = async {
        match jump {
            None => {
                let stream = TcpStream::connect((target.host.as_str(), target.port)).await?;
                stream.set_nodelay(true)?;
                client::connect_stream(config, stream, client).await
            }
            Some(jump) => {
                let (host, port) = (target.host.as_str(), target.port.into());
                let channel = jump
                    .handle
                    .channel_open_direct_tcpip(host, port, "127.0.0.1", 0)
                    .await
                    .map_err(|_| HandshakeError::JumpFailed)?;
                client::connect_stream(config, channel.into_stream(), client).await
            }
        }
    };
    timeout(CONNECT_TIMEOUT, connecting)
        .await
        .map_err(|_| HandshakeError::TimedOut)?
}

fn known_first(known: &[Algorithm]) -> Vec<Algorithm> {
    // Satu key RSA bisa dipakai dengan beberapa algoritma tanda tangan.
    let is_known = |algorithm: &Algorithm| {
        known.iter().any(|known| match (known, algorithm) {
            (Algorithm::Rsa { .. }, Algorithm::Rsa { .. }) => true,
            _ => known == algorithm,
        })
    };
    let (mut first, rest): (Vec<_>, Vec<_>) =
        Preferred::DEFAULT.key.iter().cloned().partition(is_known);
    first.extend(rest);
    first
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> std::io::Result<T> {
    spawn_blocking(work).await.map_err(std::io::Error::from)
}

pub(crate) struct Client {
    host: String,
    port: u16,
    known_hosts: Arc<KnownHosts>,
}

#[derive(Debug)]
pub(crate) enum HandshakeError {
    NewHost(Box<PublicKey>),
    Rejected(HostKeyRejection),
    KnownHosts(KnownHostsError),
    JumpFailed,
    TimedOut,
    Io(std::io::Error),
    Ssh(russh::Error),
}

impl From<russh::Error> for HandshakeError {
    fn from(error: russh::Error) -> Self {
        match error {
            russh::Error::IO(error) => Self::Io(error),
            error => Self::Ssh(error),
        }
    }
}

impl From<std::io::Error> for HandshakeError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<KnownHostsError> for HandshakeError {
    fn from(error: KnownHostsError) -> Self {
        Self::KnownHosts(error)
    }
}

impl HandshakeError {
    fn into_ssh_error(self, target: &Target) -> SshError {
        let address = target.address();
        let reason = match self {
            Self::Rejected(rejection) => return rejection.into(),
            Self::KnownHosts(error) => return error.into(),
            Self::TimedOut => return SshError::TimedOut { address },
            Self::JumpFailed => {
                let jump = target.jump.as_deref().map(Target::address);
                return SshError::JumpFailed {
                    jump: jump.unwrap_or_default(),
                    address,
                };
            }
            // Key yang baru disetujui berbeda dari yang dikirim di koneksi kedua.
            Self::NewHost(_) => "host key tidak konsisten".to_owned(),
            Self::Io(error) => error.to_string(),
            Self::Ssh(russh::Error::NoCommonAlgo { kind, .. }) => {
                format!("tidak ada algoritma {kind:?} yang didukung kedua pihak")
            }
            Self::Ssh(_) => "server menutup koneksi atau bukan server SSH".to_owned(),
        };
        SshError::Unreachable { address, reason }
    }
}

impl client::Handler for Client {
    type Error = HandshakeError;

    async fn check_server_key(
        &mut self,
        server_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        // Sertifikat tidak pernah ditawarkan, jadi server tidak boleh mengirimnya.
        let PublicKeyOrCertificate::PublicKey { key, .. } = server_key else {
            return Ok(false);
        };
        let (store, host, port) = (Arc::clone(&self.known_hosts), self.host.clone(), self.port);
        let presented = key.clone();
        let lookup = blocking(move || store.check(&host, port, &presented)).await??;

        let info = || HostKeyInfo::new(&self.host, self.port, key);
        match lookup {
            Lookup::Match => Ok(true),
            Lookup::Unknown => Err(HandshakeError::NewHost(Box::new(key.clone()))),
            Lookup::Revoked => Err(HandshakeError::Rejected(HostKeyRejection::Revoked(info()))),
            Lookup::Mismatch(known_fingerprints) => {
                Err(HandshakeError::Rejected(HostKeyRejection::Changed {
                    presented: info(),
                    known_fingerprints,
                }))
            }
        }
    }
}

impl Connection {
    /// Membuka shell dengan PTY. Output dan input dipisah supaya bisa dipakai bersamaan.
    pub async fn open_shell(&self, size: PtySize) -> Result<(ShellOutput, ShellInput), SshError> {
        let opening = async {
            let mut channel = self.handle.channel_open_session().await?;
            channel
                .request_pty(true, TERM, size.columns, size.rows, 0, 0, &[])
                .await?;
            loop {
                match channel.wait().await {
                    Some(ChannelMsg::Success) => break,
                    Some(ChannelMsg::WindowAdjusted { .. }) => {}
                    _ => return Err(SshError::ShellRefused),
                }
            }
            // Jawabannya dibaca ShellOutput, supaya output yang datang lebih awal tidak hilang.
            channel.request_shell(true).await?;
            let (output, input) = channel.split();
            Ok((ShellOutput(output), ShellInput(input)))
        };
        timeout(CHANNEL_TIMEOUT, opening)
            .await
            .unwrap_or(Err(SshError::ShellRefused))
    }

    /// Channel SFTP baru di koneksi ini. Pemakainya harus terus membaca stream-nya, dengan alasan yang sama seperti
    /// [`ShellOutput`].
    pub async fn open_sftp(
        &self,
    ) -> Result<impl AsyncRead + AsyncWrite + Unpin + Send + 'static + use<>, SshError> {
        let opening = async {
            let mut channel = self.handle.channel_open_session().await?;
            channel.request_subsystem(true, "sftp").await?;
            loop {
                match channel.wait().await {
                    Some(ChannelMsg::Success) => return Ok(channel.into_stream()),
                    Some(ChannelMsg::WindowAdjusted { .. }) => {}
                    _ => return Err(SshError::SftpRefused),
                }
            }
        };
        match timeout(CHANNEL_TIMEOUT, opening).await {
            // Server membatasi jumlah channel, misalnya dengan MaxSessions.
            Err(_) | Ok(Err(SshError::ShellRefused)) => Err(SshError::SftpRefused),
            Ok(result) => result,
        }
    }

    /// Menjalankan `command` tanpa PTY dan menunggu selesai, paling lama `limit`. `stdin` dikirim lalu ditutup; salinan
    /// yang dipegang `russh` di-zero begitu terkirim. Output yang melebihi [`MAX_EXEC_OUTPUT`] tetap dibaca tetapi dibuang,
    /// supaya koneksi tidak macet.
    pub async fn exec(
        &self,
        command: &str,
        stdin: Option<Secret>,
        limit: Duration,
    ) -> Result<ExecOutput, SshError> {
        let running = async {
            let channel = self.handle.channel_open_session().await?;
            channel.exec(true, command).await?;
            let (mut output, input) = channel.split();
            if let Some(secret) = stdin {
                input
                    .data_bytes(Bytes::from_owner(SecretBytes(secret)))
                    .await?;
            }
            input.eof().await?;
            let mut result = ExecOutput::default();
            while let Some(message) = output.wait().await {
                match message {
                    ChannelMsg::Data { data } => keep(&mut result.stdout, &data),
                    ChannelMsg::ExtendedData { data, .. } => keep(&mut result.stderr, &data),
                    ChannelMsg::ExitStatus { exit_status } => result.status = Some(exit_status),
                    ChannelMsg::Failure => return Err(SshError::ExecRefused),
                    ChannelMsg::Close => break,
                    _ => {}
                }
            }
            Ok(result)
        };
        match timeout(limit, running).await {
            Ok(Err(SshError::ShellRefused)) => Err(SshError::ExecRefused),
            Ok(result) => result,
            Err(_) => Err(SshError::ExecTimedOut),
        }
    }

    /// OS server dari `/etc/os-release`. `None` kalau tidak terbaca, misalnya server Windows atau akun yang hanya boleh
    /// SFTP. Tidak pernah gagal dengan error, karena ini hanya untuk ikon.
    pub async fn detect_os(&self) -> Option<OsInfo> {
        let output = self.exec(OS_RELEASE_COMMAND, None, OS_TIMEOUT).await.ok()?;
        if output.stdout.len() > MAX_OS_OUTPUT {
            return None;
        }
        OsInfo::parse(&String::from_utf8_lossy(&output.stdout))
    }

    /// Selesai saat koneksi ini putus: diputus server, jaringannya hilang, atau server diam terlalu lama (keep-alive).
    /// Untuk koneksi tanpa shell, misalnya tab SFTP saja, yang tidak punya output untuk menandai putusnya koneksi.
    pub async fn closed(&self) {
        let mut ticks = interval(CLOSED_CHECK);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        while !self.handle.is_closed() {
            ticks.tick().await;
        }
    }

    /// Pamit ke server sebelum memutus. Kalau server tidak merespons, koneksi tetap putus saat di-drop.
    pub async fn close(&self) {
        let mut next = Some(self);
        while let Some(connection) = next {
            let goodbye = connection
                .handle
                .disconnect(Disconnect::ByApplication, "", "");
            let _ = timeout(Duration::from_secs(1), goodbye).await;
            next = connection.jump.as_deref();
        }
    }
}

impl From<russh::Error> for SshError {
    fn from(error: russh::Error) -> Self {
        match error {
            russh::Error::ChannelOpenFailure(_) => Self::ShellRefused,
            _ => Self::Disconnected,
        }
    }
}

/// Seperti versi Java: `os-release` jauh lebih kecil dari ini, jadi yang lebih besar bukan `os-release`.
const MAX_OS_OUTPUT: usize = 16 * 1024;
const OS_TIMEOUT: Duration = Duration::from_secs(10);

/// Batas stdout dan stderr yang disimpan dari [`Connection::exec`].
pub const MAX_EXEC_OUTPUT: usize = 64 * 1024;

/// Hasil [`Connection::exec`]. Isinya dari server, jadi tidak tepercaya.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ExecOutput {
    /// `None` kalau server tidak mengirim exit code, misalnya karena perintahnya dihentikan signal.
    pub status: Option<u32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

fn keep(buffer: &mut Vec<u8>, data: &[u8]) {
    let room = MAX_EXEC_OUTPUT.saturating_sub(buffer.len());
    buffer.extend_from_slice(&data[..data.len().min(room)]);
}

#[derive(Debug, PartialEq, Eq)]
pub enum ShellEvent {
    Output(Vec<u8>),
    /// Shell selesai dengan exit code ini.
    Exit(u32),
    /// Server menolak menjalankan shell.
    Refused,
}

/// Selama antrean channel ini penuh, `russh` berhenti membaca **seluruh** koneksi. Itulah backpressure-nya, dan artinya
/// semua shell di koneksi yang sama harus terus dibaca.
pub struct ShellOutput(ChannelReadHalf);

impl ShellOutput {
    /// `None` setelah channel tertutup atau koneksi putus. Aman dibatalkan di `select!`.
    pub async fn next(&mut self) -> Option<ShellEvent> {
        loop {
            match self.0.wait().await? {
                ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => {
                    return Some(ShellEvent::Output(data.into()));
                }
                ChannelMsg::ExitStatus { exit_status } => {
                    return Some(ShellEvent::Exit(exit_status));
                }
                ChannelMsg::Failure => return Some(ShellEvent::Refused),
                ChannelMsg::Close => return None,
                _ => {}
            }
        }
    }
}

struct SecretBytes(Secret);

impl AsRef<[u8]> for SecretBytes {
    fn as_ref(&self) -> &[u8] {
        self.0.expose()
    }
}

pub struct ShellInput(ChannelWriteHalf<Msg>);

impl ShellInput {
    pub async fn write(&self, data: Vec<u8>) -> Result<(), SshError> {
        Ok(self.0.data_bytes(data).await?)
    }

    /// Salinan yang dipegang `russh` di-zero begitu selesai dikirim.
    pub async fn write_secret(&self, secret: Secret) -> Result<(), SshError> {
        let bytes = Bytes::from_owner(SecretBytes(secret));
        Ok(self.0.data_bytes(bytes).await?)
    }

    pub async fn resize(&self, size: PtySize) -> Result<(), SshError> {
        let PtySize { columns, rows } = size;
        Ok(self.0.window_change(columns, rows, 0, 0).await?)
    }
}

#[cfg(test)]
mod tests {
    use russh::keys::HashAlg;

    use super::*;

    #[test]
    fn algoritma_yang_sudah_tercatat_ditawarkan_lebih_dulu() {
        let order = known_first(&[Algorithm::Rsa { hash: None }]);

        let rsa = |hash| Algorithm::Rsa { hash };
        assert_eq!(
            order[..3],
            [
                rsa(Some(HashAlg::Sha512)),
                rsa(Some(HashAlg::Sha256)),
                rsa(None)
            ]
        );
        assert_eq!(order.len(), Preferred::DEFAULT.key.len());
        assert_eq!(known_first(&[]), *Preferred::DEFAULT.key);
    }
}
