//! Integration test ke OpenSSH sungguhan di container. Butuh Docker, jadi tidak ikut `cargo test` biasa:
//!
//! ```text
//! cargo test -p termul-ssh --test openssh -- --ignored
//! ```

#![allow(clippy::unwrap_used)] // Pengecualian di clippy.toml tidak mencakup fungsi pembantu di folder tests.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use tempfile::TempDir;
use termul_core::Secret;
use termul_ssh::host_key::{HostKeyInfo, HostKeyRejection};
use termul_ssh::{
    Answer, AuthMethod, Connection, KnownHosts, LoginTest, MAX_EXEC_OUTPUT, Outcome, Prompter,
    PtySize, ShellEvent, SshError, Target, connect, test_login,
};
use tokio::time::{Instant, timeout};
use uuid::Uuid;

const IMAGE: &str = "termul-openssh-test";
const PASSWORD: &str = "password-palsu";
const PASSPHRASE: &str = "passphrase-palsu";
const PORTS: [u16; 5] = [
    BY_PASSWORD,
    INTERACTIVE,
    BY_KEY,
    KEY_THEN_PASSWORD,
    NO_FORWARD,
];
const SIZE: PtySize = PtySize {
    columns: 100,
    rows: 30,
};

const BY_PASSWORD: u16 = 2201;
const INTERACTIVE: u16 = 2202;
const BY_KEY: u16 = 2203;
const KEY_THEN_PASSWORD: u16 = 2204;
const NO_FORWARD: u16 = 2205;
/// Tidak dipetakan ke host.
const INTERNAL: u16 = 2299;

fn docker(args: &[&str]) -> String {
    let output = Command::new("docker").args(args).output().unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "docker {args:?}: {error}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// Container, folder data, dan jawaban user untuk satu test. Container dihapus saat di-drop.
struct Server {
    container: String,
    dir: TempDir,
    known_hosts: Arc<KnownHosts>,
}

impl Server {
    async fn start() -> Self {
        static BUILT: OnceLock<()> = OnceLock::new();
        BUILT.get_or_init(|| {
            let context = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/openssh");
            docker(&["build", "-q", "-t", IMAGE, context]);
        });
        let mapped = PORTS.map(|port| format!("127.0.0.1::{port}"));
        let mut args = vec!["run", "-d", "--rm"];
        for port in &mapped {
            args.extend(["-p", port]);
        }
        args.push(IMAGE);
        let dir = tempfile::tempdir().unwrap();
        let server = Self {
            container: docker(&args),
            known_hosts: Arc::new(KnownHosts::new(dir.path().join("known_hosts"))),
            dir,
        };
        let started = Instant::now();
        while docker(&["logs", &server.container]) != "siap" {
            assert!(started.elapsed() < Duration::from_secs(30));
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        server
    }

    fn exec(&self, command: &str) -> String {
        docker(&["exec", &self.container, "sh", "-c", command])
    }

    fn target(&self, port: u16, auth: AuthMethod) -> Target {
        let mapped = docker(&["port", &self.container, &port.to_string()]);
        Target {
            profile: Uuid::nil(),
            host: "127.0.0.1".into(),
            port: mapped.rsplit(':').next().unwrap().parse().unwrap(),
            username: "dev".into(),
            auth,
            jump: None,
        }
    }

    fn key(&self, name: &str) -> AuthMethod {
        let path = self.dir.path().join(name);
        std::fs::write(&path, self.exec(&format!("cat /keys/{name}")) + "\n").unwrap();
        AuthMethod::Key(path)
    }

    async fn connect(&self, target: &Target, user: &User) -> Result<Connection, SshError> {
        connect(target, &self.known_hosts, user).await
    }

    fn known_hosts_file(&self) -> PathBuf {
        self.dir.path().join("known_hosts")
    }

    /// Jumlah proses sshd yang melayani koneksi.
    fn sessions(&self) -> String {
        self.exec("pgrep -fc '^sshd: dev' || true")
    }

    async fn wait_until_empty(&self, context: &str) {
        let started = Instant::now();
        while self.sessions() != "0" {
            assert!(started.elapsed() < Duration::from_secs(10), "{context}");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// Sekaligus memastikan tidak ada sesi yang tertinggal, dan kemajuan yang dilaporkan sama dengan hasil akhirnya.
    async fn test_login(&self, target: &Target, user: &User) -> LoginTest {
        let progress = std::sync::Mutex::new(Vec::new());
        let report = |reached: &termul_ssh::Reached| progress.lock().unwrap().push(reached.clone());
        let result = test_login(target, &self.known_hosts, user, &report).await;
        self.wait_until_empty("tes login").await;
        assert_eq!(*progress.lock().unwrap(), result.reached);
        result
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = Command::new("docker")
            .args(["rm", "-f", &self.container])
            .output();
    }
}

/// User yang jawabannya sudah ditentukan, dan mencatat semua pertanyaan.
struct User {
    trust: bool,
    answers: Mutex<Vec<&'static str>>,
    asked: Mutex<Vec<String>>,
}

impl User {
    fn answering(answers: &[&'static str]) -> Self {
        Self {
            trust: true,
            answers: Mutex::new(answers.iter().rev().copied().collect()),
            asked: Mutex::default(),
        }
    }

    fn next(&self, question: String) -> Answer<'_, Option<Secret>> {
        self.asked.lock().unwrap().push(question);
        let answer = self.answers.lock().unwrap().pop();
        Box::pin(async move { answer.map(|text| Secret::new(text.into())) })
    }

    /// Pertanyaan selain konfirmasi host key.
    fn secrets_asked(&self) -> Vec<String> {
        let asked = self.asked.lock().unwrap();
        asked.iter().filter(|q| *q != "host").cloned().collect()
    }
}

impl Prompter for User {
    fn trust_new_host<'a>(&'a self, host_key: &'a HostKeyInfo) -> Answer<'a, bool> {
        assert!(host_key.fingerprint.starts_with("SHA256:"));
        self.asked.lock().unwrap().push("host".into());
        Box::pin(async { self.trust })
    }

    fn password<'a>(&'a self, _target: &'a Target, attempt: u32) -> Answer<'a, Option<Secret>> {
        self.next(format!("password {attempt}"))
    }

    fn key_passphrase<'a>(
        &'a self,
        _target: &'a Target,
        _key_file: &'a Path,
        attempt: u32,
    ) -> Answer<'a, Option<Secret>> {
        self.next(format!("passphrase {attempt}"))
    }
}

/// Menjalankan perintah di shell interaktif sampai shell-nya selesai.
async fn run(connection: &Connection, command: &str) -> (String, Option<u32>) {
    let (mut output, input) = connection.open_shell(SIZE).await.unwrap();
    let line = format!("{command}; exit 7\n");
    input.write(line.into_bytes()).await.unwrap();
    let (mut text, mut code) = (Vec::new(), None);
    let reading = async {
        while let Some(event) = output.next().await {
            match event {
                ShellEvent::Output(bytes) => text.extend(bytes),
                ShellEvent::Exit(status) => code = Some(status),
                ShellEvent::Refused => panic!("shell ditolak"),
            }
        }
    };
    timeout(Duration::from_secs(20), reading).await.unwrap();
    (String::from_utf8_lossy(&text).into_owned(), code)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn password_diulang_setelah_salah_dan_pty_berukuran_benar() {
    let server = Server::start().await;
    let target = server.target(BY_PASSWORD, AuthMethod::Password);
    let user = User::answering(&["salah", PASSWORD]);

    let connection = server.connect(&target, &user).await.unwrap();
    let (text, code) = run(&connection, "stty size; echo $TERM").await;

    assert!(text.contains("30 100"), "{text}");
    assert!(text.contains("xterm-256color"), "{text}");
    assert_eq!(code, Some(7));
    assert_eq!(user.secrets_asked(), ["password 1", "password 2"]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn password_salah_berhenti_setelah_tiga_kali() {
    let server = Server::start().await;
    let target = server.target(BY_PASSWORD, AuthMethod::Password);
    let user = User::answering(&["salah"; 5]);

    let result = server.connect(&target, &user).await;

    assert!(matches!(result.err(), Some(SshError::AuthFailed { .. })));
    assert_eq!(user.secrets_asked().len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn batal_mengetik_password_membatalkan_koneksi() {
    let server = Server::start().await;
    let target = server.target(BY_PASSWORD, AuthMethod::Password);

    let result = server.connect(&target, &User::answering(&[])).await;

    assert!(matches!(result.err(), Some(SshError::Cancelled)));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn keyboard_interactive() {
    let server = Server::start().await;
    let target = server.target(INTERACTIVE, AuthMethod::Password);
    let user = User::answering(&["salah", PASSWORD]);

    let connection = server.connect(&target, &user).await.unwrap();

    assert!(run(&connection, "id -un").await.0.contains("dev"));
    assert_eq!(user.secrets_asked(), ["password 1", "password 2"]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn semua_jenis_key() {
    let server = Server::start().await;
    for name in ["ed25519", "ecdsa", "rsa", "rsa_pem"] {
        let target = server.target(BY_KEY, server.key(name));
        let user = User::answering(&[]);

        let result = server.connect(&target, &user).await;

        assert!(result.is_ok(), "{name}: {:?}", result.err());
        assert!(user.secrets_asked().is_empty(), "{name}");
    }

    let target = server.target(BY_KEY, server.key("ed25519_terkunci"));
    let user = User::answering(&["salah", PASSPHRASE]);
    server.connect(&target, &user).await.unwrap();
    assert_eq!(user.secrets_asked(), ["passphrase 1", "passphrase 2"]);

    let target = server.target(BY_KEY, server.key("asing"));
    let result = server.connect(&target, &User::answering(&[])).await;
    assert!(matches!(result.err(), Some(SshError::AuthFailed { .. })));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn server_yang_meminta_key_lalu_password() {
    let server = Server::start().await;
    let target = server.target(KEY_THEN_PASSWORD, server.key("ed25519"));
    let user = User::answering(&[PASSWORD]);

    server.connect(&target, &user).await.unwrap();

    assert_eq!(user.secrets_asked(), ["password 1"]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn jump_host() {
    let server = Server::start().await;
    let internal = |jump| Target {
        profile: Uuid::nil(),
        host: "localhost".into(),
        port: INTERNAL,
        username: "dev".into(),
        auth: server.key("ed25519"),
        jump: Some(Box::new(jump)),
    };
    let user = User::answering(&[PASSWORD]);
    let target = internal(server.target(BY_PASSWORD, AuthMethod::Password));

    let connection = server.connect(&target, &user).await.unwrap();
    let (text, _) = run(&connection, "echo port=${SSH_CONNECTION##* }").await;

    assert!(text.contains("port=2299"), "{text}");
    // Host key tujuan dicatat dengan alamat aslinya, bukan alamat jump host.
    let known = std::fs::read_to_string(server.known_hosts_file()).unwrap();
    assert!(known.contains("[localhost]:2299 "), "{known}");
    assert_eq!(known.lines().count(), 2);

    let target = internal(server.target(NO_FORWARD, AuthMethod::Password));
    let result = server.connect(&target, &User::answering(&[PASSWORD])).await;
    assert!(matches!(result.err(), Some(SshError::JumpFailed { .. })));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn host_baru_ditanyakan_sekali_dan_penolakan_tidak_dicatat() {
    let server = Server::start().await;
    let target = server.target(BY_KEY, server.key("ed25519"));
    let mut user = User::answering(&[]);
    user.trust = false;

    let rejected = server.connect(&target, &user).await.err();
    assert!(matches!(
        rejected,
        Some(SshError::HostKey(HostKeyRejection::RejectedByUser(_)))
    ));
    assert!(!server.known_hosts_file().exists());

    let user = User::answering(&[]);
    server.connect(&target, &user).await.unwrap();
    server.connect(&target, &user).await.unwrap();
    assert_eq!(*user.asked.lock().unwrap(), ["host"]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn host_key_yang_berubah_ditolak_sebelum_secret_diminta() {
    let server = Server::start().await;
    let target = server.target(BY_PASSWORD, AuthMethod::Password);
    let other = server.exec("cut -d' ' -f1,2 /keys/asing.pub");
    let line = format!("[127.0.0.1]:{} {other}\n", target.port);
    std::fs::write(server.known_hosts_file(), &line).unwrap();
    let user = User::answering(&[PASSWORD]);

    let result = server.connect(&target, &user).await.err();

    assert!(matches!(
        result,
        Some(SshError::HostKey(HostKeyRejection::Changed { .. }))
    ));
    assert!(user.asked.lock().unwrap().is_empty());
    let after = std::fs::read_to_string(server.known_hosts_file()).unwrap();
    assert_eq!(after, line);
}

/// Server punya host key ed25519, ecdsa, dan rsa; yang tercatat (misalnya hasil impor) hanya salah satunya.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn host_key_tercatat_dikenali_apa_pun_algoritmanya() {
    let server = Server::start().await;
    let target = server.target(BY_KEY, server.key("ed25519"));
    for name in ["rsa", "ecdsa", "ed25519"] {
        let key = server.exec(&format!("cut -d' ' -f1,2 /etc/ssh/ssh_host_{name}_key.pub"));
        let line = format!("[127.0.0.1]:{} {key}\n", target.port);
        std::fs::write(server.known_hosts_file(), line).unwrap();
        let user = User::answering(&[]);

        let result = server.connect(&target, &user).await;

        assert!(result.is_ok(), "{name}: {:?}", result.err());
        assert!(user.asked.lock().unwrap().is_empty(), "{name}");
    }
}

/// Pembaca yang lambat menahan server (backpressure), dan Ctrl+C tetap sampai.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn ctrl_c_menghentikan_output_deras() {
    let server = Server::start().await;
    let target = server.target(BY_KEY, server.key("ed25519"));
    let connection = server
        .connect(&target, &User::answering(&[]))
        .await
        .unwrap();
    let (mut output, input) = connection.open_shell(SIZE).await.unwrap();
    input.write(b"yes banjir\n".to_vec()).await.unwrap();

    let mut flood = 0;
    while flood < 5 * 1024 * 1024 {
        if let Some(ShellEvent::Output(bytes)) = output.next().await {
            flood += bytes.len();
        }
    }
    // UI berhenti membaca sebentar, lalu user menekan Ctrl+C.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let sent = Instant::now();
    let interrupt = input.write(b"\x03echo sele''sai\n".to_vec());
    let mut tail = Vec::new();
    let reading = async {
        while !tail.ends_with(b"selesai\r\n") && !contains(&tail, b"selesai\r\n") {
            match output.next().await {
                Some(ShellEvent::Output(bytes)) => tail.extend(bytes),
                other => panic!("{other:?}"),
            }
        }
    };
    let (written, read) = tokio::join!(interrupt, timeout(Duration::from_secs(10), reading));

    written.unwrap();
    read.unwrap();
    println!(
        "Ctrl+C: {} KB tersisa, {:?}",
        tail.len() / 1024,
        sent.elapsed()
    );
    assert!(tail.len() < 4 * 1024 * 1024, "{} byte", tail.len());
}

fn contains(text: &[u8], part: &[u8]) -> bool {
    let start = text.len().saturating_sub(64 * 1024);
    text[start..].windows(part.len()).any(|w| w == part)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn koneksi_yang_ditutup_tidak_tertinggal_di_server() {
    let server = Server::start().await;
    let target = Target {
        profile: Uuid::nil(),
        jump: Some(Box::new(server.target(BY_KEY, server.key("ed25519")))),
        host: "localhost".into(),
        port: INTERNAL,
        username: "dev".into(),
        auth: server.key("ed25519"),
    };
    for polite in [true, false] {
        let user = User::answering(&[]);
        let connection = server.connect(&target, &user).await.unwrap();
        let shell = connection.open_shell(SIZE).await.unwrap();
        assert_ne!(server.sessions(), "0");

        if polite {
            connection.close().await;
        } else {
            drop(connection);
        }
        drop(shell);

        server.wait_until_empty(&format!("sopan: {polite}")).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn server_yang_membeku_dianggap_putus() {
    let server = Server::start().await;
    let target = server.target(BY_KEY, server.key("ed25519"));
    let connection = server
        .connect(&target, &User::answering(&[]))
        .await
        .unwrap();
    let (mut output, _input) = connection.open_shell(SIZE).await.unwrap();

    docker(&["pause", &server.container]);
    let ended = timeout(Duration::from_secs(60), async {
        while output.next().await.is_some() {}
    })
    .await;
    docker(&["unpause", &server.container]);

    assert!(ended.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn koneksi_tanpa_shell_tahu_saat_diputus_server() {
    let server = Server::start().await;
    let target = server.target(BY_KEY, server.key("ed25519"));
    let connection = server
        .connect(&target, &User::answering(&[]))
        .await
        .unwrap();

    let still_open = timeout(Duration::from_secs(2), connection.closed()).await;
    assert!(
        still_open.is_err(),
        "koneksi yang masih hidup tidak boleh dianggap putus"
    );

    server.exec("pkill -f '^sshd: dev' || true");
    let ended = timeout(Duration::from_secs(10), connection.closed()).await;
    assert!(ended.is_ok(), "putusnya koneksi tidak terdeteksi");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn keep_alive_bernama_termul_seperti_versi_java() {
    let server = Server::start().await;
    let target = server.target(BY_KEY, server.key("ed25519"));
    let connection = server
        .connect(&target, &User::answering(&[]))
        .await
        .unwrap();

    // Keep-alive pertama dikirim 10 detik setelah login.
    tokio::time::sleep(Duration::from_secs(12)).await;
    let log = server.exec("cat /tmp/sshd_2203.log");
    drop(connection);

    assert!(log.contains("rtype keepalive@termul"), "{log}");
    assert!(!log.contains("keepalive@openssh.com"), "{log}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn tes_login_tidak_memercayai_host_baru_dan_tidak_mengirim_password() {
    let server = Server::start().await;
    let target = server.target(BY_PASSWORD, AuthMethod::Password);
    let user = User::answering(&[PASSWORD]); // Menjawab "percaya" kalau ditanya.

    let result = server.test_login(&target, &user).await;

    assert!(matches!(result.outcome, Outcome::NewHostKey(key) if key.port == target.port));
    assert!(result.reached.is_empty());
    assert!(user.asked.lock().unwrap().is_empty());
    assert!(!server.known_hosts_file().exists());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn tes_login_menutup_sesinya_apa_pun_hasilnya() {
    let server = Server::start().await;
    let by_password = server.target(BY_PASSWORD, AuthMethod::Password);
    let by_key = server.target(BY_KEY, server.key("ed25519"));
    for target in [&by_password, &by_key] {
        let connection = server.connect(target, &User::answering(&[PASSWORD])).await;
        connection.unwrap().close().await;
    }

    let user = User::answering(&[PASSWORD]);
    let result = server.test_login(&by_password, &user).await;
    assert!(matches!(
        result.outcome,
        Outcome::SignedIn { password: true }
    ));
    assert_eq!(result.reached[0].address, by_password.address());

    let result = server.test_login(&by_key, &User::answering(&[])).await;
    assert!(matches!(
        result.outcome,
        Outcome::SignedIn { password: false }
    ));

    // Password yang ditolak tidak diminta ulang.
    let user = User::answering(&["salah", PASSWORD]);
    let result = server.test_login(&by_password, &user).await;
    assert!(matches!(
        result.outcome,
        Outcome::Failed(SshError::AuthFailed { .. })
    ));
    assert_eq!(user.secrets_asked(), ["password 1"]);

    let result = server.test_login(&by_password, &User::answering(&[])).await;
    assert!(matches!(result.outcome, Outcome::SecretMissing { .. }));
    assert_eq!(result.reached.len(), 1);

    let locked = server.target(BY_KEY, server.key("ed25519_terkunci"));
    let user = User::answering(&["salah", PASSPHRASE]);
    let result = server.test_login(&locked, &user).await;
    assert!(matches!(
        result.outcome,
        Outcome::Failed(SshError::KeyFile { .. })
    ));
    assert_eq!(user.secrets_asked(), ["passphrase 1"]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn tes_login_lewat_jump_host_menutup_keduanya() {
    let server = Server::start().await;
    let target = Target {
        profile: Uuid::nil(),
        host: "localhost".into(),
        port: INTERNAL,
        username: "dev".into(),
        auth: server.key("ed25519"),
        jump: Some(Box::new(server.target(BY_PASSWORD, AuthMethod::Password))),
    };
    let connection = server.connect(&target, &User::answering(&[PASSWORD])).await;
    connection.unwrap().close().await;

    let user = User::answering(&[PASSWORD]);
    let result = server.test_login(&target, &user).await;

    // Password-nya milik jump host; tujuannya sendiri memakai key.
    assert!(matches!(
        result.outcome,
        Outcome::SignedIn { password: false }
    ));
    let addresses: Vec<_> = result.reached.iter().map(|hop| &hop.address).collect();
    let jump = target.jump.as_ref().unwrap().address();
    assert_eq!(addresses, [&jump, &target.address()]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn exec_mengirim_stdin_dan_membatasi_output() {
    let server = Server::start().await;
    let target = server.target(BY_PASSWORD, AuthMethod::Password);
    let connection = server
        .connect(&target, &User::answering(&[PASSWORD]))
        .await
        .unwrap();
    let limit = Duration::from_secs(20);

    let secret = Secret::new(b"rahasia\n".to_vec());
    let output = connection
        .exec("cat; echo galat >&2; exit 3", Some(secret), limit)
        .await
        .unwrap();
    assert_eq!(output.stdout, b"rahasia\n");
    assert_eq!(output.stderr, b"galat\n");
    assert_eq!(output.status, Some(3));

    let big = connection
        .exec("head -c 300000 /dev/zero; echo ok >&2", None, limit)
        .await
        .unwrap();
    assert_eq!(big.stdout.len(), MAX_EXEC_OUTPUT);
    assert_eq!((big.stderr.as_slice(), big.status), (&b"ok\n"[..], Some(0)));

    // Password sudo hanya lewat stdin; dengan -k sudo tidak memakai cache.
    let sudo = Secret::new(format!("{PASSWORD}\n").into_bytes());
    let root = connection
        .exec("sudo -S -k -p '' id -u", Some(sudo), limit)
        .await
        .unwrap();
    assert_eq!(
        (root.stdout.as_slice(), root.status),
        (&b"0\n"[..], Some(0))
    );

    let slow = connection
        .exec("sleep 10", None, Duration::from_secs(1))
        .await;
    assert!(matches!(slow, Err(SshError::ExecTimedOut)));
    // Koneksinya tetap bisa dipakai.
    let after = connection.exec("echo masih", None, limit).await.unwrap();
    assert_eq!(after.stdout, b"masih\n");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "butuh Docker"]
async fn os_server_terdeteksi_dari_os_release() {
    let server = Server::start().await;
    let target = server.target(BY_KEY, server.key("ed25519"));
    let connection = server
        .connect(&target, &User::answering(&[]))
        .await
        .unwrap();

    let os = connection.detect_os().await.unwrap();
    assert_eq!(
        (os.id.as_str(), os.version_id.as_deref()),
        ("debian", Some("12"))
    );
    assert!(os.pretty_name.unwrap().starts_with("Debian GNU/Linux 12"));
}
