//! Integration test ke OpenSSH sungguhan, memakai container yang sama dengan `termul-ssh`:
//!
//! ```text
//! cargo test -p termul-sftp --test openssh -- --ignored
//! ```

#![allow(clippy::unwrap_used)] // Pengecualian di clippy.toml tidak mencakup fungsi pembantu di folder tests.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tempfile::TempDir;
use termul_core::Secret;
use termul_sftp::edit::{Synced, Uploaded};
use termul_sftp::root::Password;
use termul_sftp::{Kind, Remote, Sftp, SftpError, Summary, UploadPlan};
use termul_ssh::host_key::HostKeyInfo;
use termul_ssh::{
    Answer, AuthMethod, Connection, KnownHosts, Prompter, PtySize, ShellEvent, SshError, Target,
    connect,
};
use tokio::time::{Instant, sleep, timeout};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const IMAGE: &str = "termul-openssh-test";
const PASSWORD: &str = "password-palsu";
const WITH_SFTP: u16 = 2201;
const WITHOUT_SFTP: u16 = 2202;
const ONE_SESSION: u16 = 2203;
const WITHOUT_POSIX_RENAME: u16 = 2205;
const HOME: &str = "/home/dev";

struct User;

impl Prompter for User {
    fn trust_new_host<'a>(&'a self, _host_key: &'a HostKeyInfo) -> Answer<'a, bool> {
        Box::pin(async { true }) // Container yang baru saja dibuat test ini.
    }

    fn password<'a>(&'a self, _target: &'a Target, _attempt: u32) -> Answer<'a, Option<Secret>> {
        Box::pin(async { Some(Secret::new(PASSWORD.as_bytes().to_vec())) })
    }

    fn key_passphrase<'a>(
        &'a self,
        _target: &'a Target,
        _key_file: &'a Path,
        _attempt: u32,
    ) -> Answer<'a, Option<Secret>> {
        Box::pin(async { None })
    }
}

fn docker(args: &[&str]) -> String {
    let output = Command::new("docker").args(args).output().unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "docker {args:?}: {error}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

struct Server {
    container: String,
    dir: TempDir,
}

impl Server {
    async fn start() -> Self {
        static BUILT: OnceLock<()> = OnceLock::new();
        BUILT.get_or_init(|| {
            let context = concat!(env!("CARGO_MANIFEST_DIR"), "/../termul-ssh/tests/openssh");
            docker(&["build", "-q", "-t", IMAGE, context]);
        });
        let ports = [WITH_SFTP, WITHOUT_SFTP, ONE_SESSION, WITHOUT_POSIX_RENAME]
            .map(|port| format!("127.0.0.1::{port}"));
        let mut args = vec!["run", "-d", "--rm"];
        for port in &ports {
            args.extend(["-p", port]);
        }
        args.push(IMAGE);
        let server = Self {
            container: docker(&args),
            dir: tempfile::tempdir().unwrap(),
        };
        let started = Instant::now();
        while docker(&["logs", &server.container]) != "siap" {
            assert!(started.elapsed() < Duration::from_secs(30));
            sleep(Duration::from_millis(100)).await;
        }
        server
    }

    /// Dijalankan sebagai user yang login, di folder home-nya.
    fn exec(&self, command: &str) -> String {
        let args = ["exec", "-u", "dev", "-w", "/home/dev", &self.container];
        docker(&[&args[..], &["bash", "-c", command]].concat())
    }

    fn root(&self, command: &str) -> String {
        docker(&["exec", &self.container, "bash", "-c", command])
    }

    async fn connect(&self, port: u16) -> Connection {
        let auth = if port == ONE_SESSION {
            let key = self.dir.path().join("key");
            let text = docker(&["exec", &self.container, "cat", "/keys/ed25519"]);
            fs::write(&key, text + "\n").unwrap();
            AuthMethod::Key(key)
        } else {
            AuthMethod::Password
        };
        let mapped = docker(&["port", &self.container, &port.to_string()]);
        let target = Target {
            profile: Uuid::nil(),
            host: "127.0.0.1".into(),
            port: mapped.rsplit(':').next().unwrap().parse().unwrap(),
            username: "dev".into(),
            auth,
            jump: None,
        };
        let known_hosts = Arc::new(KnownHosts::new(self.dir.path().join("known_hosts")));
        connect(&target, &known_hosts, &User).await.unwrap()
    }

    /// Folder lokal kosong untuk hasil download.
    fn local(&self) -> std::path::PathBuf {
        let local = self.dir.path().join("hasil");
        fs::create_dir_all(&local).unwrap();
        local
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = Command::new("docker")
            .args(["rm", "-f", &self.container])
            .output();
    }
}

async fn open(connection: &Connection) -> Sftp {
    Sftp::open(connection.open_sftp().await.unwrap())
        .await
        .unwrap()
}

async fn download(sftp: &Sftp, sources: &[&str], target: &Path) -> Result<Summary, SftpError> {
    let sources: Vec<_> = sources.iter().map(|source| (*source).to_owned()).collect();
    let plan = sftp.plan_download(&sources, target).await?;
    assert!(plan.existing().await.is_empty());
    sftp.download(plan, false, &|_| {}).await
}

fn names(directory: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn isi_folder_dibaca_lengkap() {
    let server = Server::start().await;
    server.exec(
        "mkdir -p a/sub && cd a && printf 12345 > .env && chmod 640 .env && ln -s sub ke-folder \
         && ln -s .env ke-file && ln -s tidak-ada putus && mkfifo pipa && touch $'byte-\\xff' \
         && mkdir ../banyak && cd ../banyak && touch {1..3000}",
    );
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;

    assert_eq!(sftp.canonicalize(".").await.unwrap(), "/home/dev");
    assert_eq!(sftp.canonicalize("a/sub/..").await.unwrap(), "/home/dev/a");

    let listing = sftp.list("/home/dev/a").await.unwrap();
    assert!(!listing.truncated);
    let mut found: Vec<_> = listing
        .entries
        .iter()
        .map(|entry| (entry.name.as_str(), entry.kind, entry.link))
        .collect();
    found.sort_by_key(|(name, ..)| *name);
    assert_eq!(
        found,
        [
            (".env", Kind::File, false),
            ("byte-\u{fffd}", Kind::File, false),
            ("ke-file", Kind::File, true),
            ("ke-folder", Kind::Directory, true),
            ("pipa", Kind::Other, false),
            ("putus", Kind::Other, true),
            ("sub", Kind::Directory, false),
        ]
    );
    let env = listing.entries.iter().find(|e| e.name == ".env").unwrap();
    assert_eq!((env.size, env.mode), (5, Some(0o640)));
    assert_eq!((env.owner.as_str(), env.group.as_str()), ("dev", "dev"));
    assert!(env.modified.is_some());

    let many = sftp.list("/home/dev/banyak").await.unwrap();
    assert_eq!(many.entries.len(), 3000);

    let error = |path: &'static str| async { sftp.list(path).await.unwrap_err() };
    assert!(matches!(error("/tidak-ada").await, SftpError::NotFound(_)));
    assert!(matches!(error("/root").await, SftpError::Denied(_)));
    // Setelah gagal, channel-nya tetap bisa dipakai.
    assert!(sftp.list("/").await.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn file_besar_dan_file_tanpa_ukuran_utuh() {
    let server = Server::start().await;
    server.exec("head -c 50000001 /dev/urandom > besar.bin; : > kosong; printf x > satu");
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let local = server.local();

    let progress = AtomicU64::new(0);
    let sources = ["besar.bin", "kosong", "satu"].map(|name| format!("/home/dev/{name}"));
    let plan = sftp.plan_download(&sources, &local).await.unwrap();
    assert_eq!(plan.bytes(), 50_000_002);
    let started = Instant::now();
    let report = |done| assert!(progress.swap(done, Ordering::Relaxed) <= done);
    let summary = sftp.download(plan, false, &report).await.unwrap();
    println!("50 MB dalam {:?}", started.elapsed());

    assert_eq!((summary.files, summary.bytes), (3, 50_000_002));
    assert_eq!(progress.into_inner(), 50_000_002);
    fs::copy(local.join("besar.bin"), server.dir.path().join("salinan")).unwrap();
    let copy = server.dir.path().join("salinan");
    docker(&[
        "cp",
        copy.to_str().unwrap(),
        &format!("{}:/tmp/salinan", server.container),
    ]);
    // `docker cp` di Linux membawa pemilik dan mode file lokal (hanya pemilik), jadi `dev` belum bisa membacanya.
    server.root("chmod 644 /tmp/salinan");
    server.exec("cmp besar.bin /tmp/salinan");
    assert_eq!(names(&local), ["besar.bin", "kosong", "satu"]);

    // Ukurannya dilaporkan 0.
    let summary = download(&sftp, &["/proc/version"], &local).await.unwrap();
    assert!(summary.bytes > 0);
    assert!(
        fs::read_to_string(local.join("version"))
            .unwrap()
            .starts_with("Linux")
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn folder_diunduh_dan_yang_tidak_bisa_dilewati() {
    let server = Server::start().await;
    server.exec(
        "mkdir -p app/sub/dalam app/kosong app/tertutup && cd app && echo 1 > sub/dalam/a.txt \
         && echo 2 > Kembar && echo 3 > kembar && echo 4 > 'a:b' && echo 5 > nul.txt && echo 6 > '..\\keluar' \
         && ln -s .. putar && ln -s sub/dalam/a.txt tautan && mkfifo pipa && echo 7 > rahasia && chmod 0 rahasia tertutup",
    );
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let local = server.local();

    let mut summary = download(&sftp, &["/home/dev/app"], &local).await.unwrap();

    let app = local.join("app");
    assert_eq!(names(&local), ["app"]);
    assert_eq!(names(&app).len(), 4, "{:?}", names(&app));
    assert_eq!(fs::read(app.join("sub/dalam/a.txt")).unwrap(), b"1\n");
    assert_eq!(fs::read(app.join("tautan")).unwrap(), b"1\n");
    assert!(app.join("kosong").is_dir());
    assert_eq!(summary.files, 3);
    summary.skipped.sort();
    let twin = summary
        .skipped
        .iter()
        .position(|path| path.to_lowercase().ends_with("/kembar"))
        .unwrap();
    summary.skipped.remove(twin);
    assert_eq!(
        summary.skipped,
        [
            "..\\keluar",
            "a:b",
            "nul.txt",
            "pipa",
            "putar",
            "rahasia",
            "tertutup"
        ]
        .map(|name| format!("/home/dev/app/{name}"))
    );

    // Kalau hanya satu file yang diminta, kegagalannya dilaporkan apa adanya.
    let denied = download(&sftp, &["/home/dev/app/rahasia"], &local).await;
    assert!(matches!(denied, Err(SftpError::Denied(_))), "{denied:?}");
    assert_eq!(names(&local), ["app"]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn file_lama_utuh_kalau_dibatalkan_atau_tidak_disetujui() {
    let server = Server::start().await;
    server.exec("head -c 200000000 /dev/zero > besar; echo baru > kecil");
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let local = server.local();
    fs::write(local.join("besar"), "lama").unwrap();
    fs::write(local.join("kecil"), "lama").unwrap();

    let plan = sftp
        .plan_download(&["/home/dev/besar".to_owned()], &local)
        .await
        .unwrap();
    assert_eq!(plan.existing().await, [local.join("besar")]);
    let started = tokio::sync::Notify::new();
    let report = |_| started.notify_one();
    tokio::select! {
        result = sftp.download(plan, true, &report) => panic!("{result:?}"),
        () = async { started.notified().await; sleep(Duration::from_millis(20)).await } => {}
    }
    // Penulisan terakhir bisa masih berjalan di thread lain.
    sleep(Duration::from_millis(300)).await;
    assert_eq!(names(&local), ["besar", "kecil"]);
    assert_eq!(fs::read(local.join("besar")).unwrap(), b"lama");

    let small = ["/home/dev/kecil".to_owned()];
    let plan = sftp.plan_download(&small, &local).await.unwrap();
    let refused = sftp.download(plan, false, &|_| {}).await;
    assert!(matches!(refused, Err(SftpError::Local { .. })));
    assert_eq!(fs::read(local.join("kecil")).unwrap(), b"lama");

    let plan = sftp.plan_download(&small, &local).await.unwrap();
    sftp.download(plan, true, &|_| {}).await.unwrap();
    assert_eq!(fs::read(local.join("kecil")).unwrap(), b"baru\n");
    assert_eq!(names(&local), ["besar", "kecil"]);
}

/// Terminal dan SFTP berbagi koneksi, jadi keduanya harus tetap jalan walaupun yang lain sibuk.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn terminal_dan_download_berjalan_bersamaan() {
    let server = Server::start().await;
    server.exec("head -c 100000000 /dev/zero > besar");
    let connection = server.connect(WITH_SFTP).await;
    let size = PtySize {
        columns: 80,
        rows: 24,
    };
    let (mut output, input) = connection.open_shell(size).await.unwrap();
    let browser = open(&connection).await;
    let transfer = open(&connection).await;
    let local = server.local();

    input.write(b"yes\r".to_vec()).await.unwrap();
    let shell = async {
        let mut received = 0;
        while let Some(event) = output.next().await {
            if let ShellEvent::Output(bytes) = event {
                received += bytes.len();
            }
        }
        received
    };
    let work = async {
        let mut slowest = Duration::ZERO;
        let copying = download(&transfer, &["/home/dev/besar"], &local);
        tokio::pin!(copying);
        loop {
            let started = Instant::now();
            tokio::select! {
                result = &mut copying => return (result.unwrap(), slowest),
                listing = browser.list("/etc") => {
                    listing.unwrap();
                    slowest = slowest.max(started.elapsed());
                }
            }
        }
    };
    let (summary, slowest) = tokio::select! {
        received = shell => panic!("shell berhenti setelah {received} byte"),
        result = timeout(Duration::from_secs(60), work) => result.unwrap(),
    };
    println!("isi folder paling lama {slowest:?}");
    assert_eq!(summary.bytes, 100_000_000);
    assert!(slowest < Duration::from_secs(5));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn server_tanpa_sftp_dan_batas_channel() {
    let server = Server::start().await;
    let without = server.connect(WITHOUT_SFTP).await;
    assert!(matches!(
        without.open_sftp().await.map(drop),
        Err(SshError::SftpRefused)
    ));

    let limited = server.connect(ONE_SESSION).await;
    let first = open(&limited).await;
    assert!(matches!(
        limited.open_sftp().await.map(drop),
        Err(SshError::SftpRefused)
    ));
    assert!(first.list("/").await.is_ok());
    // Menutup channel mengembalikan jatahnya.
    drop(first);
    let started = Instant::now();
    while limited.open_sftp().await.is_err() {
        assert!(started.elapsed() < Duration::from_secs(5));
        sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn koneksi_yang_ditutup_menghentikan_download() {
    let server = Server::start().await;
    server.exec("head -c 500000000 /dev/zero > besar");
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let local = server.local();

    let sources = ["/home/dev/besar"];
    let copying = download(&sftp, &sources, &local);
    let closing = async {
        sleep(Duration::from_millis(200)).await;
        connection.close().await;
    };
    let both = async { tokio::join!(copying, closing) };
    let (result, ()) = timeout(Duration::from_secs(10), both).await.unwrap();

    assert!(matches!(result, Err(SftpError::Closed)), "{result:?}");
    assert!(names(&local).is_empty());
}

async fn upload(
    sftp: &Sftp,
    sources: &[std::path::PathBuf],
    overwrite: bool,
) -> Result<Summary, SftpError> {
    let plan = UploadPlan::read(sources.to_vec(), HOME.to_owned(), Arc::new(|_| false)).await?;
    let existing = sftp.existing(&plan).await?;
    assert!(overwrite || existing.is_empty(), "{existing:?}");
    let never = CancellationToken::new();
    sftp.upload(plan, overwrite, &never, &|_| {}).await
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn folder_baru_ganti_nama_dan_izin() {
    let server = Server::start().await;
    server.exec("echo a > a; echo b > b; ln -s tidak-ada putus; ln -s a tautan");
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;

    sftp.make_directory(HOME, "folder baru").await.unwrap();
    server.exec("test -d 'folder baru'");
    for name in ["a", "folder baru", "putus"] {
        let made = sftp.make_directory(HOME, name).await;
        assert!(matches!(made, Err(SftpError::Exists(_))), "{made:?}");
        let renamed = sftp.rename("/home/dev/b", name).await;
        assert!(matches!(renamed, Err(SftpError::Exists(_))), "{renamed:?}");
    }
    for name in ["..", "x/y", ""] {
        let renamed = sftp.rename("/home/dev/b", name).await;
        assert!(matches!(renamed, Err(SftpError::RemoteName(_))));
    }
    assert!(matches!(
        sftp.make_directory("/etc", "x").await,
        Err(SftpError::Denied(_))
    ));
    sftp.rename("/home/dev/b", "c").await.unwrap();
    sftp.rename("/home/dev/tautan", "link").await.unwrap();
    assert_eq!(server.exec("cat a c; readlink link"), "a\nb\na");

    sftp.set_mode("/home/dev/a", 0o640).await.unwrap();
    sftp.set_mode("/home/dev/folder baru", 0o100_2750)
        .await
        .unwrap();
    assert_eq!(server.exec("stat -c %a a 'folder baru'"), "640\n2750");
    assert!(matches!(
        sftp.set_mode("/etc/passwd", 0o666).await,
        Err(SftpError::Denied(_))
    ));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn hapus_folder_tidak_mengikuti_symlink() {
    let server = Server::start().await;
    server.exec(
        "mkdir -p aman buang/a/b/c buang/banyak && echo penting > aman/data && ln -s ../aman buang/ke-folder \
         && ln -s ../../aman/data buang/a/ke-file && ln -s aman langsung && touch buang/.env $'buang/byte-\\xff' \
         && mkfifo buang/pipa && cd buang/banyak && touch {1..3000}",
    );
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let progress = AtomicU64::new(0);
    let report = |done| assert!(progress.swap(done, Ordering::Relaxed) < done);

    // Satu yang tidak valid menggagalkan semuanya sebelum ada yang dihapus.
    for bad in [
        "/",
        "/home/dev/",
        "/home/dev/langsung/",
        "/home/dev/buang/..",
        "buang",
    ] {
        let paths = ["/home/dev/aman".to_owned(), bad.to_owned()];
        let refused = sftp.delete(&paths, &report).await;
        assert!(matches!(refused, Err(SftpError::RemoteName(_))), "{bad}");
    }
    let paths = ["/home/dev/buang", "/home/dev/langsung"].map(str::to_owned);
    let deleted = sftp.delete(&paths, &report).await.unwrap();

    // 5 folder, 3000 file, 2 symlink, .env, byte, pipa, dan symlink yang dipilih langsung.
    assert_eq!(deleted, 5 + 3000 + 2 + 3 + 1);
    assert_eq!(progress.into_inner(), deleted);
    assert_eq!(server.exec("ls; cat aman/data"), "aman\npenting");

    server.root("mkdir -p /home/dev/campur/milik-root && touch /home/dev/campur/milik-root/x && chown dev /home/dev/campur");
    let refused = sftp.delete(&["/home/dev/campur".to_owned()], &|_| {}).await;
    assert!(matches!(refused, Err(SftpError::Denied(_))), "{refused:?}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn upload_file_dan_folder_utuh() {
    let server = Server::start().await;
    server.exec("mkdir -p app/lama && echo lama > app/lama/tetap && echo lama > app/a.txt");
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let local = server.local();
    let big: Vec<u8> = (0..20_000_001_u32)
        .map(|index| (index.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    fs::write(local.join("besar.bin"), &big).unwrap();
    fs::write(local.join("kosong"), "").unwrap();
    fs::create_dir_all(local.join("app/sub/dalam")).unwrap();
    fs::write(local.join("app/a.txt"), "baru").unwrap();
    fs::write(local.join("app/sub/dalam/b c"), "isi").unwrap();

    let started = Instant::now();
    let files = [local.join("besar.bin"), local.join("kosong")];
    let summary = upload(&sftp, &files, false).await.unwrap();
    println!("20 MB dalam {:?}", started.elapsed());
    assert_eq!((summary.files, summary.bytes), (2, 20_000_001));
    let copy = format!("{}:/home/dev/besar.bin", server.container);
    let back = server.dir.path().join("kembali");
    docker(&["cp", &copy, back.to_str().unwrap()]);
    assert!(fs::read(back).unwrap() == big);
    // Izin file baru mengikuti umask server.
    assert_eq!(server.exec("stat -c '%a %s' kosong"), "644 0");

    let summary = upload(&sftp, &[local.join("app")], true).await.unwrap();
    assert_eq!((summary.files, summary.skipped.len()), (2, 0));
    assert_eq!(
        server.exec("cat app/a.txt app/sub/dalam/'b c' app/lama/tetap"),
        "baruisilama"
    );
    assert_eq!(server.exec("find . -name '.termul-*'"), "");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn upload_mempertahankan_mode_grup_dan_symlink() {
    let server = Server::start().await;
    server.root("groupadd web && usermod -aG web dev");
    server.exec(
        "mkdir asli aktif && echo lama > asli/situs.conf && chmod 640 asli/situs.conf \
         && ln -s ../asli/situs.conf aktif/satu && ln -s aktif/satu situs && ln -s asli/baru belum-ada",
    );
    server.root("chgrp web /home/dev/asli/situs.conf");
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let local = server.local();
    fs::write(local.join("situs"), "baru").unwrap();
    fs::write(local.join("belum-ada"), "isi").unwrap();

    upload(&sftp, &[local.join("situs")], true).await.unwrap();
    upload(&sftp, &[local.join("belum-ada")], true)
        .await
        .unwrap();

    assert_eq!(
        server.exec("stat -c '%a %U %G' asli/situs.conf; cat asli/situs.conf; echo; readlink situs aktif/satu"),
        "640 dev web\nbaru\naktif/satu\n../asli/situs.conf"
    );
    assert_eq!(
        server.exec("cat asli/baru; readlink belum-ada"),
        "isiasli/baru"
    );

    server.exec("ln -s putar putar");
    fs::write(local.join("putar"), "x").unwrap();
    let endless = upload(&sftp, &[local.join("putar")], true).await;
    assert!(matches!(endless, Err(SftpError::Failed(_))), "{endless:?}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn upload_menolak_file_yang_pemiliknya_akan_berubah() {
    let server = Server::start().await;
    server.exec("echo lama > terkunci; chmod 444 terkunci; mkdir folder; cp /bin/sleep program; (./program 60 &) >/dev/null 2>&1");
    // Semuanya ada di folder milik dev, jadi rename saja akan berhasil.
    server.root(
        "cd /home/dev && echo lama | tee root grup asing > /dev/null && chown root:dev grup && chmod 664 grup \
         && chown dev:root asing",
    );
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let local = server.local();
    let source = |name: &str| {
        let path = local.join(name);
        fs::write(&path, "baru").unwrap();
        [path]
    };
    let before = server.exec("ls -l --time-style=full-iso terkunci root grup asing");

    let result = upload(&sftp, &source("terkunci"), true).await;
    assert!(matches!(result, Err(SftpError::Denied(_))), "{result:?}");
    let result = upload(&sftp, &source("root"), true).await;
    assert!(matches!(result, Err(SftpError::Denied(_))), "{result:?}");
    for name in ["grup", "asing"] {
        let result = upload(&sftp, &source(name), true).await;
        assert!(
            matches!(result, Err(SftpError::OwnerWouldChange(_))),
            "{result:?}"
        );
    }
    let result = upload(&sftp, &source("folder"), true).await;
    assert!(matches!(result, Err(SftpError::NotAFile(_))), "{result:?}");
    assert_eq!(
        server.exec("ls -l --time-style=full-iso terkunci root grup asing"),
        before
    );

    // Dalam satu upload, yang ditolak disebutkan dan sisanya tetap berjalan.
    let [first] = source("grup");
    let [second] = source("boleh");
    let summary = upload(&sftp, &[first, second], true).await.unwrap();
    assert_eq!(summary.files, 1);
    assert!(summary.skipped[0].contains("/home/dev/grup"));

    // Program yang sedang berjalan tetap bisa diganti.
    upload(&sftp, &source("program"), true).await.unwrap();
    assert_eq!(
        server.exec("cat boleh program; find . -name '.termul-*'"),
        "barubaru"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn upload_batal_atau_tanpa_persetujuan_membiarkan_file_lama() {
    let server = Server::start().await;
    server.exec("echo lama > besar; echo lama > kecil");
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let local = server.local();
    fs::File::create(local.join("besar"))
        .unwrap()
        .set_len(300_000_000)
        .unwrap();
    fs::write(local.join("kecil"), "baru").unwrap();
    let read =
        |name| UploadPlan::read(vec![local.join(name)], HOME.to_owned(), Arc::new(|_| false));

    let plan = read("besar").await.unwrap();
    assert_eq!(sftp.existing(&plan).await.unwrap(), ["/home/dev/besar"]);
    let cancelled = CancellationToken::new();
    let report = |done| {
        if done > 1_000_000 {
            cancelled.cancel();
        }
    };
    let result = sftp.upload(plan, true, &cancelled, &report).await;
    assert!(matches!(result, Err(SftpError::Cancelled)), "{result:?}");

    let plan = read("kecil").await.unwrap();
    let never = CancellationToken::new();
    let result = sftp.upload(plan, false, &never, &|_| {}).await;
    assert!(matches!(result, Err(SftpError::Exists(_))), "{result:?}");
    assert_eq!(
        server.exec("cat besar kecil; ls -A | grep -c termul- || true"),
        "lama\nlama\n0"
    );
}

/// Server SFTP selain OpenSSH sering tidak punya rename yang menimpa.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn upload_menimpa_tanpa_ekstensi_posix_rename() {
    let server = Server::start().await;
    server.exec("echo lama > a; chmod 600 a");
    let connection = server.connect(WITHOUT_POSIX_RENAME).await;
    let sftp = open(&connection).await;
    let source = server.local().join("a");
    fs::write(&source, "baru").unwrap();

    upload(&sftp, &[source], true).await.unwrap();

    assert_eq!(
        server.exec("cat a; stat -c ' %a' a; find . -name '.termul-*'"),
        "baru 600"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn edit_mengirim_perubahan_tanpa_crlf_dan_mempertahankan_mode() {
    let server = Server::start().await;
    server.exec(r"printf 'a=1\nb=2\n' > app.conf && chmod 640 app.conf && ln -s app.conf tautan");
    let connection = server.connect(WITH_SFTP).await;
    let sftp = Remote::Sftp(Arc::new(open(&connection).await));
    let local = server.local().join("app.conf");
    let never = CancellationToken::new();
    let remote = "/home/dev/tautan";

    let downloaded = Synced::download(&sftp, remote, &local, &|_| {}).await;
    let (mut synced, text) = downloaded.unwrap();
    assert!(text);
    let unchanged = synced.upload(&sftp, &local, remote, &never, &|_| {}).await;
    assert_eq!(unchanged.unwrap(), Uploaded::Unchanged);

    fs::write(&local, "a=1\r\nb=3\r\n").unwrap();
    let done = Uploaded::Done {
        bytes: 8,
        line_endings: true,
        backup: None,
    };
    let sent = std::sync::Mutex::new(Vec::new());
    let progress = |done| sent.lock().unwrap().push(done);
    let uploaded = synced
        .upload(&sftp, &local, remote, &never, &progress)
        .await;
    assert_eq!(uploaded.unwrap(), done);
    // Kemajuannya dihitung dari isi yang dikirim, yaitu setelah CRLF diganti LF.
    assert_eq!(sent.lock().unwrap().last(), Some(&8));
    // Salinan lokal tidak diubah di bawah editor, dan tidak dianggap berubah lagi.
    assert_eq!(fs::read(&local).unwrap(), b"a=1\r\nb=3\r\n");
    let again = synced.upload(&sftp, &local, remote, &never, &|_| {}).await;
    assert_eq!(again.unwrap(), Uploaded::Unchanged);
    assert_eq!(server.exec("grep -c $'\\r' app.conf || true"), "0");
    assert_eq!(
        server.exec("cat app.conf; stat -c %a app.conf; readlink tautan"),
        "a=1\nb=3\n640\napp.conf"
    );

    // Menyimpan berkali-kali bukan konflik dengan upload sendiri.
    fs::write(&local, "a=1\nb=4\n").unwrap();
    synced
        .upload(&sftp, &local, remote, &never, &|_| {})
        .await
        .unwrap();
    let after = server.exec("tail -1 app.conf; ls -A | grep -c termul- || true");
    assert_eq!(after, "b=4\n0");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn edit_tidak_menimpa_perubahan_orang_lain() {
    let server = Server::start().await;
    server.exec("echo awal > a");
    let connection = server.connect(WITH_SFTP).await;
    let sftp = Remote::Sftp(Arc::new(open(&connection).await));
    let local = server.local().join("a");
    let never = CancellationToken::new();
    let remote = "/home/dev/a";
    let downloaded = Synced::download(&sftp, remote, &local, &|_| {}).await;
    let (mut synced, _) = downloaded.unwrap();

    server.exec("echo orang lain > a");
    fs::write(&local, "saya\n").unwrap();
    let refused = synced.upload(&sftp, &local, remote, &never, &|_| {}).await;
    assert!(matches!(refused, Err(SftpError::Changed(_))));
    assert_eq!(server.exec("cat a"), "orang lain");

    // Yang disetujui hanya versi yang dilihat user, bukan perubahan setelahnya.
    let seen = sftp.version(remote).await.unwrap();
    server.exec("echo lebih baru lagi > a");
    synced.accept(seen);
    let refused = synced.upload(&sftp, &local, remote, &never, &|_| {}).await;
    assert!(matches!(refused, Err(SftpError::Changed(_))));
    synced.accept(sftp.version(remote).await.unwrap());
    synced
        .upload(&sftp, &local, remote, &never, &|_| {})
        .await
        .unwrap();
    assert_eq!(server.exec("cat a"), "saya");

    // Berubah selama isinya dikirim.
    fs::write(&local, vec![b'x'; 40 * 1024 * 1024]).unwrap();
    let container = server.container.clone();
    let meanwhile = tokio::task::spawn_blocking(move || {
        let script = "cd /home/dev; until ls .termul-*.tmp 2>/dev/null; do :; done; echo sela > a";
        let args = ["exec", "-u", "dev", &container, "timeout", "20"];
        docker(&[&args[..], &["bash", "-c", script]].concat())
    });
    sleep(Duration::from_secs(1)).await;
    let refused = synced.upload(&sftp, &local, remote, &never, &|_| {}).await;
    meanwhile.await.unwrap();
    assert!(matches!(refused, Err(SftpError::Changed(_))), "{refused:?}");
    let after = server.exec("cat a; ls -A | grep -c termul- || true");
    assert_eq!(after, "sela\n0");

    server.exec("rm a");
    fs::write(&local, "saya lagi\n").unwrap();
    let refused = synced.upload(&sftp, &local, remote, &never, &|_| {}).await;
    assert!(matches!(refused, Err(SftpError::Changed(_))));
    assert_eq!(sftp.version(remote).await.unwrap(), None);
    synced.accept(None);
    synced
        .upload(&sftp, &local, remote, &never, &|_| {})
        .await
        .unwrap();
    assert_eq!(server.exec("cat a"), "saya lagi");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn file_yang_tidak_bisa_diganti_diketahui_sebelum_diedit() {
    let server = Server::start().await;
    server.exec("touch milikku terkunci && chmod 400 terkunci && mkdir folder");
    server.root("cd /home/dev && touch root && chmod 666 root");
    server.root("mkdir /srv/r && touch /srv/r/a && chmod 666 /srv/r/a");
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;

    sftp.require_replaceable("/home/dev/milikku").await.unwrap();
    let check = async |path| sftp.require_replaceable(path).await.unwrap_err();
    let error = check("/home/dev/terkunci").await;
    assert!(matches!(error, SftpError::Denied(_)), "{error}");
    let error = check("/home/dev/root").await;
    assert!(matches!(error, SftpError::OwnerWouldChange(_)), "{error}");
    let error = check("/srv/r/a").await; // Foldernya tidak bisa ditulis.
    assert!(matches!(error, SftpError::Denied(_)), "{error}");
    let error = check("/home/dev/folder").await;
    assert!(matches!(error, SftpError::NotAFile(_)), "{error}");
    let error = check("/home/dev/hilang").await;
    assert!(matches!(error, SftpError::NotFound(_)), "{error}");
    assert_eq!(server.exec("ls -A | grep -c termul- || true"), "0");
}

/// File milik root yang bisa dibaca user `dev` lewat grupnya, seperti di test Java.
fn root_file(server: &Server) -> &'static str {
    server.root(
        "mkdir -p /etc/termul && printf 'valid lama\\n' > /etc/termul/app.conf \
         && chown root:dev /etc/termul/app.conf && chmod 640 /etc/termul/app.conf \
         && ln -s app.conf /etc/termul/link.conf",
    );
    "/etc/termul/app.conf"
}

fn typed(password: &str) -> Password {
    Password::Typed(Secret::new(password.as_bytes().to_vec()))
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn root_mempertahankan_pemilik_dan_mode_serta_membuat_backup() {
    let server = Server::start().await;
    let target = root_file(&server);
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let before = sftp.version(target).await.unwrap();

    let installed = sftp
        .install_as_root(
            &connection,
            b"valid baru\n",
            target,
            before,
            "",
            typed(PASSWORD),
            &|_| {},
        )
        .await
        .unwrap();

    assert_eq!(server.root("cat /etc/termul/app.conf"), "valid baru");
    assert_eq!(
        server.root("stat -c '%U:%G %a' /etc/termul/app.conf"),
        "root:dev 640"
    );
    assert!(installed.backup.starts_with("/var/backups/termul/"));
    assert_eq!(
        server.root(&format!("cat '{}'", installed.backup)),
        "valid lama"
    );
    assert_eq!(server.root("stat -c %a /var/backups/termul"), "700");
    assert_eq!(server.root("ls -d /tmp/termul-* 2>/dev/null; true"), "");
    assert_eq!(installed.version.map(|version| version.size), Some(11));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn root_validasi_gagal_mengembalikan_isi_lama() {
    let server = Server::start().await;
    let target = root_file(&server);
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let before = server.root("stat -c '%s %Y %U %a' /etc/termul/app.conf");
    let hook = r#"grep -q valid "$TERMUL_FILE" || { echo "isi tidak valid" >&2; exit 1; }"#;

    let refused = sftp
        .install_as_root(
            &connection,
            b"rusak\n",
            target,
            None,
            hook,
            typed(PASSWORD),
            &|_| {},
        )
        .await;

    match refused {
        Err(SftpError::Validation {
            rolled_back,
            output,
            ..
        }) => {
            assert!(rolled_back);
            assert!(output.contains("isi tidak valid"), "{output}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(server.root("cat /etc/termul/app.conf"), "valid lama");
    // Waktu ubahnya tetap, jadi edit berikutnya tidak dianggap konflik.
    assert_eq!(
        server.root("stat -c '%s %Y %U %a' /etc/termul/app.conf"),
        before
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn root_password_salah_tidak_mengubah_apa_pun() {
    let server = Server::start().await;
    let target = root_file(&server);
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;

    let typed_wrong = sftp
        .install_as_root(
            &connection,
            b"valid baru\n",
            target,
            None,
            "",
            typed("salah"),
            &|_| {},
        )
        .await;
    assert!(matches!(
        typed_wrong,
        Err(SftpError::SudoWrongPassword { stored: false })
    ));
    let stored = Password::Stored(Secret::new(b"juga-salah".to_vec()));
    let stored_wrong = sftp
        .install_as_root(
            &connection,
            b"valid baru\n",
            target,
            None,
            "",
            stored,
            &|_| {},
        )
        .await;
    assert!(matches!(
        stored_wrong,
        Err(SftpError::SudoWrongPassword { stored: true })
    ));
    assert_eq!(server.root("cat /etc/termul/app.conf"), "valid lama");
    assert_eq!(server.root("ls -d /tmp/termul-* 2>/dev/null; true"), "");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn root_tanpa_password_hanya_jalan_dengan_nopasswd() {
    let server = Server::start().await;
    let target = root_file(&server);
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;

    let asked = sftp
        .install_as_root(
            &connection,
            b"valid baru\n",
            target,
            None,
            "",
            Password::None,
            &|_| {},
        )
        .await;
    assert!(
        matches!(asked, Err(SftpError::SudoPasswordNeeded)),
        "{asked:?}"
    );
    assert_eq!(server.root("cat /etc/termul/app.conf"), "valid lama");

    server.root("echo 'dev ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/dev");
    sftp.install_as_root(
        &connection,
        b"valid baru\n",
        target,
        None,
        "",
        Password::None,
        &|_| {},
    )
    .await
    .unwrap();
    assert_eq!(server.root("cat /etc/termul/app.conf"), "valid baru");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn root_symlink_tetap_symlink_dan_konflik_ditolak() {
    let server = Server::start().await;
    root_file(&server);
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let link = "/etc/termul/link.conf";

    let seen = sftp.version(link).await.unwrap();
    sftp.install_as_root(
        &connection,
        b"valid lewat link\n",
        link,
        seen,
        "",
        typed(PASSWORD),
        &|_| {},
    )
    .await
    .unwrap();
    assert_eq!(server.root("readlink /etc/termul/link.conf"), "app.conf");
    assert_eq!(server.root("cat /etc/termul/app.conf"), "valid lewat link");

    // Versi yang dilihat user sudah lama: orang lain mengubahnya sejak itu.
    // Panjangnya berbeda: waktu ubah dari SFTP hanya teliti sampai detik.
    server.root("echo orang lain sekali > /etc/termul/app.conf");
    let refused = sftp
        .install_as_root(
            &connection,
            b"punya saya\n",
            link,
            seen,
            "",
            typed(PASSWORD),
            &|_| {},
        )
        .await;
    assert!(matches!(refused, Err(SftpError::Changed(_))), "{refused:?}");
    assert_eq!(server.root("cat /etc/termul/app.conf"), "orang lain sekali");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn root_nama_file_aneh_tidak_menjadi_perintah() {
    let server = Server::start().await;
    root_file(&server);
    let name = "a'b;$(touch disusupi)`touch disusupi2` c.conf";
    server.root(&format!("cd /etc/termul && touch -- {}", shell(name)));
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let path = format!("/etc/termul/{name}");

    sftp.install_as_root(
        &connection,
        b"aman\n",
        &path,
        None,
        "",
        typed(PASSWORD),
        &|_| {},
    )
    .await
    .unwrap();
    assert_eq!(
        server.root(&format!("cd /etc/termul && cat -- {}", shell(name))),
        "aman"
    );
    assert_eq!(
        server.root("find / -xdev -name 'disusupi*' 2>/dev/null; true"),
        ""
    );
}

/// Kutip tunggal untuk perintah test.
fn shell(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn root_file_yang_tidak_bisa_dibaca_disalin_lewat_sudo() {
    let server = Server::start().await;
    // Seperti file yang dibuat dengan `sudo nano` di folder milik user.
    server.root("printf 'rahasia lama\n' > /home/dev/nano.save && chmod 600 /home/dev/nano.save");
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;
    let remote = "/home/dev/nano.save";
    let local = server.local().join("nano.save");
    assert!(matches!(
        Synced::download(
            &Remote::Sftp(Arc::new(open(&connection).await)),
            remote,
            &local,
            &|_| {}
        )
        .await,
        Err(SftpError::Denied(_))
    ));

    let needs =
        Synced::download_as_root(&sftp, &connection, remote, &local, Password::None, &|_| {}).await;
    assert!(
        matches!(needs, Err(SftpError::SudoPasswordNeeded)),
        "{needs:?}"
    );
    let (mut synced, text) =
        Synced::download_as_root(&sftp, &connection, remote, &local, typed(PASSWORD), &|_| {})
            .await
            .unwrap();
    assert!(text);
    assert_eq!(fs::read(&local).unwrap(), b"rahasia lama\n");
    assert_eq!(server.root("ls -d /tmp/termul-* 2>/dev/null; true"), "");

    fs::write(&local, "rahasia baru\n").unwrap();
    let sent = std::sync::Mutex::new(Vec::new());
    let progress = |done| sent.lock().unwrap().push(done);
    let uploaded = synced
        .upload_as_root(
            &sftp,
            &connection,
            &local,
            remote,
            "",
            typed(PASSWORD),
            &progress,
        )
        .await
        .unwrap();
    // Dihitung dari isi yang dikirim ke file sementara, sebelum script sudo memasangnya.
    assert_eq!(sent.lock().unwrap().last(), Some(&13));
    assert!(matches!(
        uploaded,
        Uploaded::Done {
            backup: Some(_),
            ..
        }
    ));
    assert_eq!(
        server.root("cat /home/dev/nano.save; stat -c '%U %a' /home/dev/nano.save"),
        "rahasia baru\nroot 600"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn peek_hanya_membaca_awal_file() {
    let server = Server::start().await;
    server.exec("printf 'PK' > app.jar && head -c 5000000 /dev/zero >> app.jar && printf 'pendek' > kecil.txt");
    let connection = server.connect(WITH_SFTP).await;
    let sftp = open(&connection).await;

    let start = sftp.peek("/home/dev/app.jar", 8192).await.unwrap();
    assert_eq!((start.len(), &start[..2]), (8192, &b"PK"[..]));
    assert_eq!(
        sftp.peek("/home/dev/kecil.txt", 8192).await.unwrap(),
        b"pendek"
    );
    assert!(matches!(
        sftp.peek("/home/dev/hilang", 10).await,
        Err(SftpError::NotFound(_))
    ));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn salin_antar_server_lewat_sftp() {
    let server = Server::start().await;
    server.exec(
        "mkdir -p app/conf app/kosong tujuan && printf 'port: 80' > app/conf/app.yml && printf halo > app/readme.txt \
         && ln -s readme.txt app/tautan && ln -s conf app/folder-tautan && printf '#!/bin/sh\\n' > run.sh \
         && chmod 750 run.sh",
    );
    let connection = server.connect(WITH_SFTP).await;
    let source = Remote::Sftp(Arc::new(open(&connection).await));
    let target = Remote::Sftp(Arc::new(open(&connection).await));
    let never = CancellationToken::new();
    let sources = [format!("{HOME}/app"), format!("{HOME}/run.sh")];

    let plan = source
        .plan_copy(&sources, &format!("{HOME}/tujuan"), true)
        .await
        .unwrap();
    let summary = target
        .copy_from(&source, plan, false, &never, &|_| {})
        .await
        .unwrap();
    // Symlink ke file diikuti; symlink ke folder dilewati karena bisa berputar.
    assert_eq!((summary.files, summary.bytes), (4, 8 + 4 + 4 + 10));
    assert_eq!(summary.skipped, [format!("{HOME}/app/folder-tautan")]);
    assert_eq!(server.exec("cat tujuan/app/tautan"), "halo");
    assert_eq!(server.exec("cat tujuan/app/conf/app.yml"), "port: 80");
    assert_eq!(server.exec("ls -A tujuan/app/kosong"), "");
    assert_eq!(server.exec("stat -c %a tujuan/run.sh"), "750");
    assert_eq!(server.exec("ls -A tujuan"), "app\nrun.sh");

    let inside = source
        .plan_copy(&sources[..1], &format!("{HOME}/app"), true)
        .await;
    assert!(matches!(inside, Err(SftpError::IntoItself(_))));
    // Dari server lain, path yang sama bukan file yang sama.
    let plan = source.plan_copy(&sources[1..], HOME, false).await.unwrap();
    assert_eq!(
        target.existing_paths(plan.roots()).await.unwrap(),
        [format!("{HOME}/run.sh")]
    );
}
