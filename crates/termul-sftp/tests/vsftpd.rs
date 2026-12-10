//! Integration test ke vsftpd sungguhan: FTPS eksplisit, FTPS implisit, dan FTP biasa, dengan sertifikat self-signed dan
//! `require_ssl_reuse=YES` (kanal data wajib melanjutkan sesi TLS kanal kontrol).
//!
//! ```text
//! cargo test -p termul-sftp --test vsftpd -- --ignored
//! ```
//!
//! Port passive dipetakan ke nomor yang sama di host, jadi test-nya berjalan satu per satu.

#![allow(clippy::unwrap_used)] // Pengecualian di clippy.toml tidak mencakup fungsi pembantu di folder tests.

use std::fs;
use std::process::Command;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use termul_core::Secret;
use termul_sftp::ftp::{ConnectError, Ftp, FtpTarget, Security};
use termul_sftp::{Kind, SftpError, UploadPlan};
use tokio::sync::{Mutex, MutexGuard};
use tokio::time::{Instant, sleep};
use tokio_util::sync::CancellationToken;

const IMAGE: &str = "termul-vsftpd-test";
const PASSWORD: &str = "password-palsu";
const EXPLICIT: u16 = 2121;
const IMPLICIT: u16 = 9990;
const PLAIN: u16 = 2122;
const HOME: &str = "/home/dev";

static SERIAL: Mutex<()> = Mutex::const_new(());

fn docker(args: &[&str]) -> String {
    let output = Command::new("docker").args(args).output().unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "docker {args:?}: {error}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

struct Server {
    container: String,
    _serial: MutexGuard<'static, ()>,
}

impl Server {
    async fn start() -> Self {
        let serial = SERIAL.lock().await;
        static BUILT: OnceLock<()> = OnceLock::new();
        BUILT.get_or_init(|| {
            let context = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vsftpd");
            docker(&["build", "-q", "-t", IMAGE, context]);
        });
        let ports = [EXPLICIT, IMPLICIT, PLAIN].map(|port| format!("127.0.0.1::{port}"));
        let mut args = vec![
            "run",
            "-d",
            "--rm",
            "-p",
            "127.0.0.1:30100-30111:30100-30111",
        ];
        for port in &ports {
            args.extend(["-p", port]);
        }
        args.push(IMAGE);
        let server = Self {
            container: docker(&args),
            _serial: serial,
        };
        let started = Instant::now();
        while docker(&["logs", &server.container]) != "siap" {
            assert!(started.elapsed() < Duration::from_secs(30));
            sleep(Duration::from_millis(100)).await;
        }
        server
    }

    fn target(&self, port: u16, security: Security) -> FtpTarget {
        let mapped = docker(&["port", &self.container, &port.to_string()]);
        FtpTarget {
            host: "127.0.0.1".into(),
            port: mapped.rsplit(':').next().unwrap().parse().unwrap(),
            username: "dev".into(),
            security,
        }
    }

    fn exec(&self, command: &str) -> String {
        docker(&[
            "exec",
            "-u",
            "dev",
            "-w",
            HOME,
            &self.container,
            "sh",
            "-c",
            command,
        ])
    }

    /// Fingerprint sertifikat server, dari penolakan pertama.
    async fn fingerprint(&self, target: &FtpTarget) -> String {
        match Ftp::connect(target, &password(), None, None).await {
            Err(ConnectError::UnknownCertificate(certificate)) => certificate.fingerprint,
            other => panic!(
                "sertifikat self-signed harus ditolak dulu: {:?}",
                other.err()
            ),
        }
    }

    async fn trusted(&self, port: u16, security: Security) -> Ftp {
        let target = self.target(port, security);
        let known = self.fingerprint(&target).await;
        Ftp::connect(&target, &password(), Some(known), None)
            .await
            .unwrap()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = Command::new("docker")
            .args(["rm", "-f", &self.container])
            .output();
    }
}

fn password() -> Secret {
    Secret::new(PASSWORD.as_bytes().to_vec())
}

fn nothing_protected() -> termul_sftp::Protected {
    Arc::new(|_| false)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn sertifikat_self_signed_ditanya_sekali_dan_yang_berubah_ditolak() {
    let server = Server::start().await;
    let target = server.target(EXPLICIT, Security::Explicit);

    let refused = Ftp::connect(&target, &password(), None, None).await;
    let Err(ConnectError::UnknownCertificate(certificate)) = refused else {
        panic!("harus ditanyakan dulu");
    };
    assert!(certificate.fingerprint.starts_with("SHA256:"));
    assert_eq!(
        (certificate.host.as_str(), certificate.port),
        ("127.0.0.1", target.port)
    );

    let known = Some(certificate.fingerprint.clone());
    let ftp = Ftp::connect(&target, &password(), known.clone(), None)
        .await
        .unwrap();
    assert_eq!(ftp.certificate(), known.as_deref());

    let changed = Ftp::connect(&target, &password(), Some("SHA256:lama".into()), None).await;
    assert!(
        matches!(changed, Err(ConnectError::ChangedCertificate { known, .. }) if known == "SHA256:lama")
    );

    // Koneksi lain di tab yang sama wajib memakai sertifikat yang sama dengan koneksi pertama.
    let pinned = Ftp::connect(&target, &password(), known, Some("SHA256:lain".into())).await;
    assert!(pinned.is_err());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn password_salah_ditolak() {
    let server = Server::start().await;
    let target = server.target(PLAIN, Security::None);
    let wrong = Secret::new(b"salah".to_vec());
    let result = Ftp::connect(&target, &wrong, None, None).await;
    assert!(
        matches!(result, Err(ConnectError::LoginRejected { .. })),
        "{:?}",
        result.err()
    );
}

/// Upload, lihat isi folder, download, lalu upload yang menimpa, lewat kanal data yang memakai ulang sesi TLS.
async fn bolak_balik(ftp: &Ftp, server: &Server) {
    let local = tempfile::tempdir().unwrap();
    let source = local.path().join("app.conf");
    fs::write(&source, "v1").unwrap();

    let home = ftp.canonicalize(".").await.unwrap();
    assert_eq!(home, HOME);
    ftp.make_directory(HOME, "situs").await.unwrap();
    let folder = format!("{HOME}/situs");
    let plan = UploadPlan::read(vec![source.clone()], folder.clone(), nothing_protected())
        .await
        .unwrap();
    let progress = |_| {};
    let uploaded = ftp
        .upload(plan, false, &CancellationToken::new(), &progress)
        .await
        .unwrap();
    assert_eq!((uploaded.files, uploaded.bytes), (1, 2));

    let listing = ftp.list(&folder).await.unwrap();
    let names: Vec<_> = listing
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(names, ["app.conf"]);
    assert_eq!(
        (listing.entries[0].kind, listing.entries[0].size),
        (Kind::File, 2)
    );

    // Menimpa mempertahankan mode file lama, dan tidak meninggalkan file sementara.
    let path = format!("{folder}/app.conf");
    ftp.set_mode(&path, 0o600).await.unwrap();
    fs::write(&source, "v2 lebih panjang").unwrap();
    let plan = UploadPlan::read(vec![source.clone()], folder.clone(), nothing_protected())
        .await
        .unwrap();
    assert_eq!(
        ftp.existing(&plan).await.unwrap(),
        std::slice::from_ref(&path)
    );
    let refused = ftp
        .upload(plan, false, &CancellationToken::new(), &progress)
        .await;
    assert!(matches!(refused, Err(SftpError::Exists(_))));
    let plan = UploadPlan::read(vec![source], folder.clone(), nothing_protected())
        .await
        .unwrap();
    ftp.upload(plan, true, &CancellationToken::new(), &progress)
        .await
        .unwrap();
    assert_eq!(server.exec("ls -A situs"), "app.conf");
    assert_eq!(server.exec("stat -c %a situs/app.conf"), "600");
    let version = ftp.version(&path).await.unwrap().unwrap();
    assert_eq!(version.size, 16);
    assert!(version.modified.is_some());

    let back = local.path().join("unduhan");
    fs::create_dir(&back).unwrap();
    let plan = ftp
        .plan_download(std::slice::from_ref(&folder), &back)
        .await
        .unwrap();
    let summary = ftp.download(plan, false, &progress).await.unwrap();
    assert_eq!(summary.files, 1);
    assert_eq!(
        fs::read_to_string(back.join("situs/app.conf")).unwrap(),
        "v2 lebih panjang"
    );

    ftp.rename(&path, "baru.conf").await.unwrap();
    assert!(matches!(
        ftp.rename(&format!("{folder}/baru.conf"), "baru.conf")
            .await,
        Err(SftpError::Exists(_))
    ));
    let deleted = ftp
        .delete(std::slice::from_ref(&folder), &progress)
        .await
        .unwrap();
    assert_eq!(deleted, 2);
    assert_eq!(server.exec("ls -A"), "");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn ftps_eksplisit_bolak_balik() {
    let server = Server::start().await;
    let ftp = server.trusted(EXPLICIT, Security::Explicit).await;
    bolak_balik(&ftp, &server).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn ftps_implisit_bolak_balik() {
    let server = Server::start().await;
    let ftp = server.trusted(IMPLICIT, Security::Implicit).await;
    bolak_balik(&ftp, &server).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn ftp_biasa_bolak_balik() {
    let server = Server::start().await;
    let target = server.target(PLAIN, Security::None);
    let ftp = Ftp::connect(&target, &password(), None, None)
        .await
        .unwrap();
    assert_eq!(ftp.certificate(), None);
    bolak_balik(&ftp, &server).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn upload_yang_dibatalkan_tidak_meninggalkan_file_sementara() {
    let server = Server::start().await;
    let target = server.target(PLAIN, Security::None);
    let ftp = Ftp::connect(&target, &password(), None, None)
        .await
        .unwrap();
    let local = tempfile::tempdir().unwrap();
    let source = local.path().join("besar.bin");
    fs::write(&source, vec![7; 20 * 1024 * 1024]).unwrap();
    let plan = UploadPlan::read(vec![source], HOME.into(), nothing_protected())
        .await
        .unwrap();
    let cancelled = CancellationToken::new();
    let stop = cancelled.clone();
    let progress = move |done| {
        if done > 1024 * 1024 {
            stop.cancel();
        }
    };
    let result = ftp.upload(plan, false, &cancelled, &progress).await;
    assert!(matches!(result, Err(SftpError::Cancelled)), "{result:?}");
    assert_eq!(server.exec("ls -A"), "");
}
