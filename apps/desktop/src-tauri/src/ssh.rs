//! Tab SSH. Satu task per tab memegang koneksi dan shell-nya; tab yang ditutup menghentikan task itu.
//!
//! Status dan error ditulis ke terminal, supaya urutannya dengan output server selalu benar.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Deserialize;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{State, WebviewWindow};
use termul_core::AppPaths;
use termul_ssh::{
    AuthMethod, KnownHosts, PtySize, ShellEvent, ShellInput, ShellOutput, SshError, Target, connect,
};
use tokio::sync::{Semaphore, mpsc};
use tokio::time::{Instant, timeout_at};

use crate::prompts::NativePrompter;

/// Byte yang boleh dikirim tanpa konfirmasi UI. Harus jauh di atas `ACK_EVERY` di TerminalView.tsx.
const MAX_IN_FLIGHT: usize = 512 * 1024;
/// Server mengirim banyak paket kecil, dan satu IPC per paket jauh lebih mahal daripada isinya.
const MAX_BATCH: usize = 64 * 1024;
const FLUSH_INTERVAL: Duration = Duration::from_millis(8);
const MAX_QUEUED_INPUT: usize = 256;
const MAX_TABS: usize = 32;
const MAX_PTY_SIDE: u32 = 2000;

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AuthInput {
    Key { path: PathBuf },
    Password,
    DefaultKeys,
}

#[derive(Debug, Deserialize)]
pub struct TargetInput {
    host: String,
    port: u16,
    username: String,
    auth: AuthInput,
    jump: Option<Box<Self>>,
}

impl TargetInput {
    fn into_target(self) -> Result<Target, String> {
        let invalid = |text: &str| {
            text.is_empty() || text.contains(|c: char| c.is_whitespace() || c.is_control())
        };
        if invalid(&self.host) {
            return Err("Host belum diisi atau berisi spasi".to_owned());
        }
        if invalid(&self.username) {
            return Err("Username belum diisi atau berisi spasi".to_owned());
        }
        if self.port == 0 {
            return Err("Port harus 1–65535".to_owned());
        }
        let auth = match self.auth {
            AuthInput::Key { path } if path.as_os_str().is_empty() => {
                return Err("File private key belum diisi".to_owned());
            }
            AuthInput::Key { path } => AuthMethod::Key(path),
            AuthInput::Password => AuthMethod::Password,
            AuthInput::DefaultKeys => AuthMethod::DefaultKeys,
        };
        Ok(Target {
            host: self.host,
            port: self.port,
            username: self.username,
            auth,
            jump: match self.jump {
                Some(jump) => Some(Box::new(jump.into_target()?)),
                None => None,
            },
        })
    }
}

enum Input {
    Data(Vec<u8>),
    Resize(PtySize),
}

/// Output ke satu terminal, dengan backpressure: pengirim menunggu saat UI tertinggal.
struct Screen {
    output: Channel<InvokeResponseBody>,
    credit: Semaphore,
}

impl Screen {
    fn new(output: Channel<InvokeResponseBody>) -> Self {
        Self {
            output,
            credit: Semaphore::new(MAX_IN_FLIGHT),
        }
    }

    async fn print(&self, bytes: Vec<u8>) {
        let size = u32::try_from(bytes.len().min(MAX_IN_FLIGHT)).unwrap_or(u32::MAX);
        if let Ok(credit) = self.credit.acquire_many(size).await {
            credit.forget(); // Dikembalikan oleh ack.
            // Gagal hanya kalau webview sudah ditutup.
            let _ = self.output.send(InvokeResponseBody::Raw(bytes));
        }
    }

    fn ack(&self, bytes: usize) {
        let in_flight = MAX_IN_FLIGHT.saturating_sub(self.credit.available_permits());
        self.credit.add_permits(bytes.min(in_flight));
    }

    /// Baris dari aplikasi, bukan dari server. `color` adalah kode warna ANSI.
    async fn note(&self, color: u8, text: &str) {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        self.print(format!("\x1b[0m\x1b[{color}m{text}\x1b[0m\r\n").into_bytes())
            .await;
    }
}

struct Tab {
    /// Task tab berhenti saat sender ini di-drop.
    input: mpsc::Sender<Input>,
    screen: Arc<Screen>,
}

pub struct Sessions {
    tabs: Mutex<HashMap<u32, Tab>>,
    known_hosts: Arc<KnownHosts>,
    prompter: NativePrompter,
}

impl Sessions {
    pub fn new(paths: &AppPaths) -> Self {
        Self {
            tabs: Mutex::default(),
            known_hosts: Arc::new(KnownHosts::new(paths.known_hosts_file())),
            prompter: NativePrompter::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<u32, Tab>> {
        self.tabs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn send(&self, id: u32, input: Input) -> Result<(), String> {
        let tabs = self.lock();
        let tab = tabs.get(&id).ok_or("Tab tidak ditemukan")?;
        match tab.input.try_send(input) {
            // Tertutup berarti koneksinya sudah berakhir, dan terminal sudah menyebutkannya.
            Ok(()) | Err(mpsc::error::TrySendError::Closed(_)) => Ok(()),
            Err(mpsc::error::TrySendError::Full(_)) => {
                Err("Server belum menerima input sebelumnya".to_owned())
            }
        }
    }
}

fn pty_size(columns: u32, rows: u32) -> PtySize {
    PtySize {
        columns: columns.clamp(1, MAX_PTY_SIDE),
        rows: rows.clamp(1, MAX_PTY_SIDE),
    }
}

#[tauri::command]
pub fn ssh_open(
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    id: u32,
    target: TargetInput,
    columns: u32,
    rows: u32,
    on_output: Channel<InvokeResponseBody>,
) -> Result<(), String> {
    let target = target.into_target()?;
    let (sender, receiver) = mpsc::channel(MAX_QUEUED_INPUT);
    let screen = Arc::new(Screen::new(on_output));
    {
        let mut tabs = sessions.lock();
        if tabs.len() >= MAX_TABS && !tabs.contains_key(&id) {
            return Err(format!("Paling banyak {MAX_TABS} tab SSH"));
        }
        let tab = Tab {
            input: sender,
            screen: Arc::clone(&screen),
        };
        tabs.insert(id, tab);
    }
    let known_hosts = Arc::clone(&sessions.known_hosts);
    let prompter = sessions.prompter.for_window(&window);
    tauri::async_runtime::spawn(async move {
        let session = Session {
            target,
            size: pty_size(columns, rows),
            screen: &screen,
        };
        let (color, text) = match session.run(receiver, &known_hosts, &prompter).await {
            Ok(None) => (36, "Koneksi ditutup".to_owned()),
            Ok(Some(code)) => (36, format!("Shell selesai ({code})")),
            Err(error) => (31, error.to_string()),
        };
        // Output terakhir server bisa berhenti di tengah baris.
        screen.print(b"\r\n".to_vec()).await;
        screen.note(color, &text).await;
    });
    Ok(())
}

// Command sinkron dijalankan berurutan, jadi urutan ketikan terjaga.
#[tauri::command]
pub fn ssh_input(sessions: State<'_, Sessions>, id: u32, data: String) -> Result<(), String> {
    sessions.send(id, Input::Data(data.into_bytes()))
}

#[tauri::command]
pub fn ssh_resize(
    sessions: State<'_, Sessions>,
    id: u32,
    columns: u32,
    rows: u32,
) -> Result<(), String> {
    sessions.send(id, Input::Resize(pty_size(columns, rows)))
}

#[tauri::command]
pub fn ssh_ack(sessions: State<'_, Sessions>, id: u32, bytes: usize) {
    // Konfirmasi terakhir bisa tiba setelah tab ditutup.
    if let Some(tab) = sessions.lock().get(&id) {
        tab.screen.ack(bytes);
    }
}

#[tauri::command]
pub fn ssh_close(sessions: State<'_, Sessions>, id: u32) {
    if let Some(tab) = sessions.lock().remove(&id) {
        // Task yang sedang menunggu UI harus ikut berhenti.
        tab.screen.credit.close();
    }
}

struct Session<'a> {
    target: Target,
    size: PtySize,
    screen: &'a Screen,
}

impl Session<'_> {
    /// Hasilnya exit code shell, atau `None` kalau koneksi berakhir tanpa exit code.
    async fn run(
        mut self,
        mut input: mpsc::Receiver<Input>,
        known_hosts: &Arc<KnownHosts>,
        prompter: &NativePrompter,
    ) -> Result<Option<u32>, SshError> {
        let address = self.target.address();
        self.screen
            .note(36, &format!("Menyambung ke {address}..."))
            .await;

        let target = self.target.clone();
        let connection = tokio::select! {
            result = connect(&target, known_hosts, prompter) => result?,
            () = self.wait_for_close(&mut input) => return Err(SshError::Cancelled),
        };
        let (mut output, shell_input) = connection.open_shell(self.size).await?;

        // Keduanya berjalan bersamaan: server yang tidak membaca input tidak boleh menahan output.
        let exit = tokio::select! {
            exit = self.pump_output(&mut output) => exit,
            result = pump_input(&mut input, &shell_input) => result.map(|()| None),
        };
        connection.close().await;
        exit
    }

    /// Selama menyambung, ukuran terakhir diingat dan ketikan diabaikan.
    async fn wait_for_close(&mut self, input: &mut mpsc::Receiver<Input>) {
        while let Some(event) = input.recv().await {
            if let Input::Resize(size) = event {
                self.size = size;
            }
        }
    }

    async fn pump_output(&self, output: &mut ShellOutput) -> Result<Option<u32>, SshError> {
        let mut exit = None;
        let mut batch = Vec::new();
        let mut next_flush = Instant::now();
        loop {
            // Output pertama setelah jeda, misalnya echo ketikan, langsung dikirim karena batas waktunya sudah lewat.
            let event = if batch.is_empty() {
                Ok(output.next().await)
            } else {
                timeout_at(next_flush, output.next()).await
            };
            let ended = matches!(event, Ok(None));
            let waited = event.is_err();
            match event {
                Ok(Some(ShellEvent::Output(bytes))) => batch.extend(bytes),
                Ok(Some(ShellEvent::Exit(code))) => exit = Some(code),
                Ok(Some(ShellEvent::Refused)) => return Err(SshError::ShellRefused),
                Ok(None) | Err(_) => {}
            }
            if !batch.is_empty() && (ended || waited || batch.len() >= MAX_BATCH) {
                self.screen.print(std::mem::take(&mut batch)).await;
                next_flush = Instant::now() + FLUSH_INTERVAL;
            }
            if ended {
                return exit.map(Some).ok_or(SshError::Disconnected);
            }
        }
    }
}

/// Selesai saat tab ditutup.
async fn pump_input(input: &mut mpsc::Receiver<Input>, shell: &ShellInput) -> Result<(), SshError> {
    while let Some(event) = input.recv().await {
        match event {
            Input::Data(data) => shell.write(data).await?,
            Input::Resize(size) => shell.resize(size).await?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc as std_mpsc;

    use super::*;

    fn target(json: &str) -> Result<Target, String> {
        serde_json::from_str::<TargetInput>(json)
            .unwrap()
            .into_target()
    }

    #[test]
    fn target_dari_ui_diperiksa_termasuk_jump_host() {
        let valid = target(
            r#"{"host":"db","port":22,"username":"dev","auth":{"kind":"key","path":"k"},
                "jump":{"host":"bastion","port":2222,"username":"dev","auth":{"kind":"defaultKeys"}}}"#,
        )
        .unwrap();
        assert_eq!(valid.auth, AuthMethod::Key("k".into()));
        assert_eq!(valid.jump.unwrap().address(), "dev@bastion:2222");

        for json in [
            r#"{"host":"","port":22,"username":"dev","auth":{"kind":"password"}}"#,
            r#"{"host":"a b","port":22,"username":"dev","auth":{"kind":"password"}}"#,
            r#"{"host":"a","port":0,"username":"dev","auth":{"kind":"password"}}"#,
            r#"{"host":"a","port":22,"username":"d\u001b","auth":{"kind":"password"}}"#,
            r#"{"host":"a","port":22,"username":"dev","auth":{"kind":"key","path":""}}"#,
            r#"{"host":"a","port":22,"username":"dev","auth":{"kind":"password"},
                "jump":{"host":"","port":22,"username":"dev","auth":{"kind":"password"}}}"#,
        ] {
            assert!(target(json).is_err(), "{json}");
        }
    }

    #[test]
    fn output_menunggu_konfirmasi_ui_dan_ack_berlebih_diabaikan() {
        let (sender, received) = std_mpsc::channel();
        let screen = Arc::new(Screen::new(Channel::new(move |_| {
            let _ = sender.send(());
            Ok(())
        })));
        let runtime = tokio::runtime::Builder::new_multi_thread().build().unwrap();
        let writer = Arc::clone(&screen);
        runtime.spawn(async move {
            for _ in 0..5 {
                writer.print(vec![0; MAX_IN_FLIGHT / 2]).await;
            }
        });
        let arrived = || {
            std::iter::from_fn(|| received.recv_timeout(Duration::from_millis(200)).ok()).count()
        };

        assert_eq!(arrived(), 2);
        screen.ack(usize::MAX); // Paling banyak mengembalikan yang memang sedang dikirim.
        assert_eq!(arrived(), 2);
        screen.credit.close();
        assert_eq!(arrived(), 0);
    }
}
