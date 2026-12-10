//! Panel file lewat FTP dan FTPS (ADR 0018). Satu [`Ftp`] adalah satu koneksi kontrol yang sudah login; satu koneksi hanya
//! bisa menjalankan satu perintah atau transfer, jadi perintahnya bergantian.
//!
//! Sertifikat FTPS diterima kalau lolos validasi OS, atau kalau fingerprint-nya sudah dipercaya user ([`KnownCerts`]).
//! Semua koneksi kanal data, dan koneksi lain di tab yang sama, wajib memakai sertifikat yang sama dengan koneksi
//! pertama. Password hanya dikirim setelah sertifikatnya diterima.

pub mod certs;
mod operations;

pub use certs::{CertsError, KnownCerts, fingerprint, fingerprint_hex};

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex as StdMutex, PoisonError};
use std::time::Duration;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, ClientConfig, DigitallySignedStruct, SignatureScheme};
use suppaftp::tokio::{AsyncRustlsConnector, AsyncRustlsFtpStream, ImplAsyncFtpStream};
use suppaftp::types::FileType;
use suppaftp::{FtpError, Status};
use termul_core::Secret;
use tokio::net::TcpStream;
use tokio::sync::Mutex;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;

use crate::SftpError;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Satu perintah di koneksi kontrol, termasuk menunggu jawaban server.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(60);

type Stream = AsyncRustlsFtpStream;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Security {
    /// `AUTH TLS` setelah tersambung, biasanya port 21.
    Explicit,
    /// TLS sejak awal, biasanya port 990.
    Implicit,
    /// Tanpa enkripsi.
    None,
}

#[derive(Debug, Clone)]
pub struct FtpTarget {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub security: Security,
}

impl FtpTarget {
    /// `user@host`, ditambah port kalau bukan bawaannya.
    pub fn address(&self) -> String {
        let usual = match self.security {
            Security::Implicit => 990,
            Security::Explicit | Security::None => 21,
        };
        let port = if self.port == usual {
            String::new()
        } else {
            format!(":{}", self.port)
        };
        format!("{}@{}{port}", self.username, self.host)
    }
}

/// Sertifikat yang ditolak validasi OS dan belum dipercaya user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificate {
    pub host: String,
    pub port: u16,
    /// `SHA256:<base64>`.
    pub fingerprint: String,
    /// `AB:CD:...`, seperti `openssl x509 -fingerprint -sha256`.
    pub fingerprint_hex: String,
    /// Kenapa OS menolaknya, untuk user.
    pub reason: String,
}

/// Pesannya untuk user, tanpa teks dari server.
#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    #[error("Tidak bisa tersambung ke {address}: {reason}")]
    Unreachable { address: String, reason: String },
    #[error("{address} tidak merespons")]
    TimedOut { address: String },
    /// Belum pernah dipercaya; user bisa memercayainya lalu menyambung lagi.
    #[error("Sertifikat FTPS {}:{} belum dipercaya ({})", .0.host, .0.port, .0.reason)]
    UnknownCertificate(Box<Certificate>),
    /// Tidak ada pilihan untuk menerimanya, seperti host key SSH yang berubah.
    #[error(
        "Sertifikat FTPS {}:{} BERUBAH, koneksi ditolak. Tercatat {known}, sekarang {}. Kalau penggantian ini memang \
         disengaja admin server, lupakan sertifikat lamanya dari menu host, lalu sambungkan lagi",
        .presented.host, .presented.port, .presented.fingerprint
    )]
    ChangedCertificate {
        presented: Box<Certificate>,
        known: String,
    },
    #[error("Sambungan aman ke {address} gagal: {reason}")]
    Tls { address: String, reason: String },
    #[error("Server {address} tidak mendukung FTPS (AUTH TLS ditolak)")]
    NoTls { address: String },
    #[error("Login ke {address} ditolak")]
    LoginRejected { address: String },
    #[error("Password berisi karakter yang tidak bisa dikirim lewat FTP")]
    InvalidPassword,
    #[error("Server {address} menolak koneksi: {reason}")]
    Refused { address: String, reason: String },
}

/// Satu koneksi FTP yang sudah login.
pub struct Ftp {
    stream: Mutex<Stream>,
    /// Folder awal setelah login, untuk path relatif.
    home: String,
    /// Server mendukung `MLSD`/`MLST`: waktu sampai detik dan jenis file yang jelas.
    machine_listing: bool,
    /// Sertifikat yang dipakai koneksi ini, untuk mengharuskan koneksi berikutnya di tab yang sama memakai yang sama.
    certificate: Option<String>,
    /// Pernah putus atau macet; jawaban server bisa tertukar, jadi tidak dipakai lagi.
    broken: AtomicBool,
}

impl Ftp {
    /// Menyambung dan login. `known` adalah fingerprint yang sudah dipercaya user untuk server ini; `pinned` adalah
    /// sertifikat koneksi pertama tab ini, yang wajib sama.
    pub async fn connect(
        target: &FtpTarget,
        password: &Secret,
        known: Option<String>,
        pinned: Option<String>,
    ) -> Result<Self, ConnectError> {
        Self::open(target, known, pinned)
            .await?
            .login(password)
            .await
    }

    /// Menyambung dan memeriksa sertifikat, tanpa login. Password baru diminta setelah sertifikatnya diterima.
    pub async fn open(
        target: &FtpTarget,
        known: Option<String>,
        pinned: Option<String>,
    ) -> Result<Unauthenticated, ConnectError> {
        let address = target.address();
        let verifier = Arc::new(Pinning::new(&address, known.clone(), pinned)?);
        let connected = timeout(CONNECT_TIMEOUT, open(target, &verifier)).await;
        match connected {
            Err(_) => Err(ConnectError::TimedOut { address }),
            Ok(Ok(stream)) => Ok(Unauthenticated {
                stream,
                username: target.username.clone(),
                address,
                certificate: verifier.accepted(),
            }),
            Ok(Err(error)) => Err(match verifier.rejected() {
                Some(presented) => match known {
                    Some(known) if known != presented.fingerprint => {
                        ConnectError::ChangedCertificate {
                            presented: Box::new(Certificate {
                                host: target.host.clone(),
                                port: target.port,
                                ..presented
                            }),
                            known,
                        }
                    }
                    _ => ConnectError::UnknownCertificate(Box::new(Certificate {
                        host: target.host.clone(),
                        port: target.port,
                        ..presented
                    })),
                },
                None => connect_error(&address, error),
            }),
        }
    }

    /// Fingerprint sertifikat koneksi ini; `None` untuk FTP tanpa TLS.
    pub fn certificate(&self) -> Option<&str> {
        self.certificate.as_deref()
    }

    /// Pamit ke server. Kalau tidak dijawab, koneksinya tetap putus saat di-drop.
    pub async fn close(&self) {
        let mut stream = self.stream.lock().await;
        let _ = timeout(Duration::from_secs(1), stream.quit()).await;
    }
}

/// Koneksi yang sertifikatnya sudah diterima, tetapi belum login.
pub struct Unauthenticated {
    stream: Stream,
    username: String,
    address: String,
    certificate: Option<String>,
}

impl Unauthenticated {
    /// Password tidak pernah menjadi `String`; suppaftp menyalinnya ke perintah `PASS`, yang tidak dicatat log aplikasi
    /// (ADR 0018).
    pub async fn login(mut self, password: &Secret) -> Result<Ftp, ConnectError> {
        let address = self.address;
        let password =
            std::str::from_utf8(password.expose()).map_err(|_| ConnectError::InvalidPassword)?;
        if password.contains(['\r', '\n']) {
            return Err(ConnectError::InvalidPassword);
        }
        let login = self.stream.login(self.username.as_str(), password);
        match timeout(COMMAND_TIMEOUT, login).await {
            Err(_) => return Err(ConnectError::TimedOut { address }),
            Ok(Err(FtpError::UnexpectedResponse(_))) => {
                return Err(ConnectError::LoginRejected { address });
            }
            Ok(Err(error)) => return Err(connect_error(&address, error)),
            Ok(Ok(())) => {}
        }
        let prepared = timeout(COMMAND_TIMEOUT, prepare(&mut self.stream)).await;
        let (home, machine_listing) = match prepared {
            Err(_) => return Err(ConnectError::TimedOut { address }),
            Ok(Err(error)) => return Err(connect_error(&address, error)),
            Ok(Ok(prepared)) => prepared,
        };
        Ok(Ftp {
            stream: Mutex::new(self.stream),
            home,
            machine_listing,
            certificate: self.certificate,
            broken: AtomicBool::new(false),
        })
    }
}

async fn open(target: &FtpTarget, verifier: &Arc<Pinning>) -> Result<Stream, FtpError> {
    let socket = TcpStream::connect((target.host.as_str(), target.port))
        .await
        .map_err(FtpError::ConnectionError)?;
    let connector = || connector(verifier);
    let mut stream = match target.security {
        Security::Implicit => {
            let mut stream =
                Stream::connect_secure_implicit_with_stream(socket, connector()?, &target.host)
                    .await?;
            // suppaftp hanya mengirimnya untuk TLS eksplisit. Tanpa ini, server menganggap kanal datanya tanpa TLS.
            stream
                .custom_command("PBSZ 0", &[Status::CommandOk])
                .await?;
            stream
                .custom_command("PROT P", &[Status::CommandOk])
                .await?;
            stream
        }
        Security::Explicit => {
            let plain = Stream::connect_with_stream(socket).await?;
            plain.into_secure(connector()?, &target.host).await?
        }
        Security::None => Stream::connect_with_stream(socket).await?,
    };
    // Alamat dari jawaban PASV diabaikan; kanal data selalu ke server yang sama dengan koneksi kontrol.
    stream.set_passive_nat_workaround(true);
    Ok(stream)
}

/// Satu konfigurasi TLS per koneksi kontrol, supaya kanal datanya melanjutkan sesi TLS koneksi ini sendiri (server seperti
/// vsftpd mewajibkannya).
fn connector(verifier: &Arc<Pinning>) -> Result<AsyncRustlsConnector, FtpError> {
    let config = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(|error| FtpError::SecureError(error.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::clone(verifier) as Arc<dyn ServerCertVerifier>)
        .with_no_client_auth();
    Ok(AsyncRustlsConnector::from(TlsConnector::from(Arc::new(
        config,
    ))))
}

/// *ring*, sama dengan russh, supaya tidak ada pustaka kriptografi kedua.
#[expect(
    deprecated,
    reason = "versi ring tanpa algoritma post-quantum; FTPS tidak membutuhkannya"
)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

/// Mode biner, nama UTF-8, lalu folder awal dan kemampuan server.
async fn prepare(stream: &mut Stream) -> Result<(String, bool), FtpError> {
    stream.transfer_type(FileType::Binary).await?;
    // Server yang tidak mengenalnya tetap bisa dipakai.
    let _ = stream
        .custom_command("OPTS UTF8 ON", &[Status::CommandOk])
        .await;
    let machine_listing = match stream.feat().await {
        Ok(features) => features
            .keys()
            .any(|feature| feature.eq_ignore_ascii_case("MLST")),
        Err(_) => false,
    };
    let home = stream.pwd().await?;
    let home = if home.starts_with('/') {
        home
    } else {
        "/".to_owned()
    };
    Ok((home, machine_listing))
}

fn connect_error(address: &str, error: FtpError) -> ConnectError {
    let address = address.to_owned();
    match error {
        FtpError::ConnectionError(error) => ConnectError::Unreachable {
            address,
            reason: error.kind().to_string(),
        },
        FtpError::SecureError(reason) => ConnectError::Tls { address, reason },
        FtpError::UnexpectedResponse(response) if response.status == Status::NotLoggedIn => {
            ConnectError::LoginRejected { address }
        }
        FtpError::UnexpectedResponse(response) => {
            // AUTH TLS yang ditolak.
            if matches!(response.status.code(), 500..=504 | 534) {
                ConnectError::NoTls { address }
            } else {
                ConnectError::Refused {
                    address,
                    reason: response.status.code().to_string(),
                }
            }
        }
        other => ConnectError::Refused {
            address,
            reason: kind(&other).to_owned(),
        },
    }
}

fn kind(error: &FtpError) -> &'static str {
    match error {
        FtpError::BadResponse => "jawaban tidak dikenal",
        _ => "kesalahan protokol",
    }
}

/// Memeriksa sertifikat setiap jabat tangan TLS di satu koneksi: kontrol dan semua kanal datanya.
#[derive(Debug)]
struct Pinning {
    os: rustls_platform_verifier::Verifier,
    known: Option<String>,
    state: StdMutex<Seen>,
}

#[derive(Debug, Default)]
struct Seen {
    /// Sertifikat yang sudah diterima. Jabat tangan berikutnya wajib sama.
    accepted: Option<String>,
    rejected: Option<Certificate>,
}

impl Pinning {
    fn new(
        address: &str,
        known: Option<String>,
        pinned: Option<String>,
    ) -> Result<Self, ConnectError> {
        let os = rustls_platform_verifier::Verifier::new(provider()).map_err(|error| {
            ConnectError::Tls {
                address: address.to_owned(),
                reason: error.to_string(),
            }
        })?;
        Ok(Self {
            os,
            known,
            state: StdMutex::new(Seen {
                accepted: pinned,
                rejected: None,
            }),
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Seen> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn rejected(&self) -> Option<Certificate> {
        self.lock().rejected.clone()
    }

    fn accepted(&self) -> Option<String> {
        self.lock().accepted.clone()
    }
}

impl ServerCertVerifier for Pinning {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let presented = fingerprint(end_entity);
        let mut seen = self.lock();
        if let Some(accepted) = &seen.accepted {
            return if *accepted == presented {
                Ok(ServerCertVerified::assertion())
            } else {
                Err(rustls::Error::InvalidCertificate(
                    CertificateError::ApplicationVerificationFailure,
                ))
            };
        }
        let checked =
            self.os
                .verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now);
        match checked {
            Ok(verified) => {
                seen.accepted = Some(presented);
                Ok(verified)
            }
            Err(_) if self.known.as_deref() == Some(presented.as_str()) => {
                seen.accepted = Some(presented);
                Ok(ServerCertVerified::assertion())
            }
            Err(error) => {
                seen.rejected = Some(Certificate {
                    host: String::new(),
                    port: 0,
                    fingerprint: presented,
                    fingerprint_hex: fingerprint_hex(end_entity),
                    reason: reason(&error).to_owned(),
                });
                Err(error)
            }
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.os.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.os.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.os.supported_verify_schemes()
    }
}

fn reason(error: &rustls::Error) -> &'static str {
    match error {
        rustls::Error::InvalidCertificate(error) => match error {
            CertificateError::UnknownIssuer => "penerbitnya tidak dikenal, misalnya self-signed",
            CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. } => {
                "bukan untuk nama host ini"
            }
            CertificateError::Expired | CertificateError::ExpiredContext { .. } => {
                "sudah kedaluwarsa"
            }
            CertificateError::NotValidYet | CertificateError::NotValidYetContext { .. } => {
                "belum berlaku"
            }
            CertificateError::Revoked => "sudah dicabut",
            _ => "tidak lolos pemeriksaan",
        },
        _ => "tidak lolos pemeriksaan",
    }
}

/// Kesalahan operasi file, dengan `path` sebagai keterangan.
fn file_error(error: FtpError, path: &str) -> SftpError {
    match error {
        FtpError::UnexpectedResponse(response) => match response.status.code() {
            421 | 426 => SftpError::Closed,
            530 | 532 => SftpError::Denied(path.to_owned()),
            _ => SftpError::Failed(path.to_owned()),
        },
        FtpError::ConnectionError(_) => SftpError::Closed,
        _ => SftpError::Failed(path.to_owned()),
    }
}

/// `Ftp` dibuat setelah login, jadi perintah dijalankan bergantian di koneksi kontrolnya.
async fn command<T>(
    work: impl Future<Output = Result<T, FtpError>>,
    path: &str,
) -> Result<T, SftpError> {
    match timeout(COMMAND_TIMEOUT, work).await {
        Err(_) => Err(SftpError::TimedOut),
        Ok(result) => result.map_err(|error| file_error(error, path)),
    }
}

// Dipakai `operations`.
type Guard<'a> =
    tokio::sync::MutexGuard<'a, ImplAsyncFtpStream<suppaftp::tokio::AsyncRustlsStream>>;
