//! Tab terminal lokal: PowerShell, cmd, Git Bash, distro WSL, atau shell login di macOS dan Linux. Fitur khusus SSH
//! (panel file, remote edit, password dari vault) tidak ada di sini, dan tidak ada secret yang dikirim ke proses lokal.
//!
//! UI memilih shell lewat key dari `shell_list`, bukan lewat perintahnya, jadi webview tidak bisa menjalankan
//! perintah sembarang.

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::State;
use tauri::ipc::{Channel, InvokeResponseBody};
use termul_core::local_shell::{self, Shell};
use termul_platform::pty::{self, Control, Size, Spawned};
use tokio::sync::{mpsc, oneshot};
use tokio::task::spawn_blocking;
use tokio::time::{Instant, sleep_until};

use crate::ssh::{Input, Notice, Opened, Screen, Sessions, TabState, end_tab, pty_size};

/// Potongan output yang menunggu dikirim ke UI. Kecil, supaya proses yang menulis deras tertahan PTY.
const MAX_QUEUED_OUTPUT: usize = 8;
const READ_SIZE: usize = 64 * 1024;
/// Setelah proses selesai atau tab ditutup, sisa output ditunggu selama ini sebelum task berhenti.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(2);

/// Shell yang terdeteksi terakhir kali. `shell_open` hanya menjalankan shell dari daftar ini.
#[derive(Default)]
pub struct LocalShells(Mutex<Vec<Shell>>);

impl LocalShells {
    fn find(&self, key: &str) -> Option<Shell> {
        let shells = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        shells.iter().find(|shell| shell.key == key).cloned()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellChoice {
    key: String,
    name: String,
    /// Nama file programnya, sebagai keterangan.
    program: String,
}

/// Mendeteksi ulang shell yang terpasang. Yang pertama adalah pilihan utama.
#[tauri::command]
pub async fn shell_list(shells: State<'_, LocalShells>) -> Result<Vec<ShellChoice>, String> {
    let detected = spawn_blocking(|| {
        let distros = termul_platform::wsl::list_output()
            .map(|output| local_shell::wsl_distro_names(&output))
            .unwrap_or_default();
        local_shell::detect_current(&distros)
    })
    .await
    .map_err(|_| "Daftar terminal lokal gagal dibaca".to_owned())?;
    let choices = detected
        .iter()
        .map(|shell| ShellChoice {
            key: shell.key.clone(),
            name: shell.name.clone(),
            program: shell.program().to_owned(),
        })
        .collect();
    *shells.0.lock().unwrap_or_else(PoisonError::into_inner) = detected;
    Ok(choices)
}

/// Menjalankan shell di tab `id`. Dipanggil lagi dengan id yang sama untuk menjalankan ulang setelah shell selesai.
#[tauri::command]
#[expect(clippy::too_many_arguments, reason = "argumen command Tauri")]
pub fn shell_open(
    sessions: State<'_, Sessions>,
    shells: State<'_, LocalShells>,
    id: u32,
    shell: String,
    columns: u32,
    rows: u32,
    on_output: Channel<InvokeResponseBody>,
    on_state: Channel<TabState>,
) -> Result<(), String> {
    let shell = shells
        .find(&shell)
        .ok_or("Terminal lokal tidak ditemukan")?;
    let opened = sessions.open_tab(id, None, on_output)?;
    let size = pty_size(columns, rows);
    tauri::async_runtime::spawn(async move {
        let Opened {
            input,
            closed,
            connected,
            screen,
            ..
        } = opened;
        let size = Size {
            columns: size.columns,
            rows: size.rows,
        };
        let notice = match run(&shell, size, input, closed, &connected, &on_state, &screen).await {
            Ok(Some(code)) => {
                log::info!("Terminal lokal {} selesai ({code})", shell.name);
                Notice::info(format!("Shell selesai ({code})"))
            }
            Ok(None) => Notice::info("Terminal ditutup".to_owned()),
            Err(error) => {
                log::warn!("Terminal lokal {} gagal dijalankan: {error}", shell.name);
                Notice::error(format!("{} gagal dijalankan", shell.name))
            }
        };
        end_tab(&connected, &screen, &on_state, notice, false).await;
    });
    Ok(())
}

/// Menjalankan shell sampai selesai (`Some(exit code)`) atau tab ditutup (`None`).
async fn run(
    shell: &Shell,
    size: Size,
    input: mpsc::Receiver<Input>,
    mut closed: oneshot::Receiver<()>,
    connected: &AtomicBool,
    state: &Channel<TabState>,
    screen: &Screen,
) -> Result<Option<u32>, String> {
    let command = shell.start_command();
    let extra = local_shell::extra_environment(&|name| std::env::var(name).ok());
    let home = std::env::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let spawned = spawn_blocking(move || pty::spawn(&command, &home, &extra, size))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    let Spawned {
        output,
        input: writer,
        control,
        process,
        mut killer,
    } = spawned;
    // Di-drop untuk menutup PTY, supaya pembaca output selesai. Juga dipakai thread input untuk mengubah ukuran.
    let control = Arc::new(Mutex::new(Some(control)));
    let close_pty = {
        let control = Arc::clone(&control);
        move || {
            drop(
                control
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take(),
            )
        }
    };

    connected.store(true, Ordering::Relaxed);
    // Gagal hanya kalau webview sudah ditutup.
    let _ = state.send(TabState::Connected);

    std::thread::spawn(move || write_input(input, writer, &control));
    let (sender, mut chunks) = mpsc::channel(MAX_QUEUED_OUTPUT);
    std::thread::spawn(move || read_output(output, &sender));
    let mut exit = spawn_blocking(move || process.wait());

    let mut code = None;
    let mut exited = false;
    let mut stopping = false;
    let mut deadline = None;
    loop {
        tokio::select! {
            chunk = chunks.recv() => match chunk {
                Some(bytes) => screen.print(bytes).await,
                None => break,
            },
            _ = &mut closed, if !stopping => {
                stopping = true;
                killer.kill();
                close_pty();
                deadline.get_or_insert(Instant::now() + DRAIN_TIMEOUT);
            }
            result = &mut exit, if !exited => {
                exited = true;
                code = result.ok().and_then(Result::ok);
                close_pty();
                deadline.get_or_insert(Instant::now() + DRAIN_TIMEOUT);
            }
            () = sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() => break,
        }
    }
    // Pembaca output bisa selesai lebih dulu, misalnya saat proses menutup output-nya sendiri.
    if !exited && !stopping {
        tokio::select! {
            result = &mut exit => code = result.ok().and_then(Result::ok),
            () = sleep_until(Instant::now() + DRAIN_TIMEOUT) => killer.kill(),
        }
    }
    close_pty();
    Ok(if stopping { None } else { code })
}

/// Thread input: ketikan dan ukuran dari UI ke PTY. Berhenti saat tab ditutup atau diganti.
fn write_input(
    mut input: mpsc::Receiver<Input>,
    mut writer: Box<dyn Write + Send>,
    control: &Mutex<Option<Control>>,
) {
    while let Some(next) = input.blocking_recv() {
        match next {
            Input::Data(bytes) => {
                if writer
                    .write_all(&bytes)
                    .and_then(|()| writer.flush())
                    .is_err()
                {
                    break;
                }
            }
            Input::Resize(size) => {
                if let Some(control) = control
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .as_ref()
                {
                    let _ = control.resize(Size {
                        columns: size.columns,
                        rows: size.rows,
                    });
                }
            }
            // `ssh_inject` menolak tab lokal; kalau tetap sampai, secret di-zero saat di-drop di sini.
            Input::Secret(_) => {}
        }
    }
}

/// Thread output: membaca PTY sampai selesai. Antrean yang penuh menahan pembacaan, dan proses ikut tertahan.
fn read_output(mut output: Box<dyn std::io::Read + Send>, chunks: &mpsc::Sender<Vec<u8>>) {
    let mut buffer = vec![0; READ_SIZE];
    while let Ok(read) = output.read(&mut buffer) {
        if read == 0 || chunks.blocking_send(buffer[..read].to_vec()).is_err() {
            break;
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    struct Running {
        task: tokio::task::JoinHandle<Result<Option<u32>, String>>,
        input: mpsc::Sender<Input>,
        close: oneshot::Sender<()>,
        output: Arc<Mutex<Vec<u8>>>,
    }

    /// Menjalankan `run` seperti `shell_open`, dengan UI tiruan yang menjawab pertanyaan posisi kursor seperti xterm.js.
    fn start(command: &[&str]) -> Running {
        let shell = Shell {
            key: "uji".to_owned(),
            name: "uji".to_owned(),
            command: command.iter().map(|&part| part.to_owned()).collect(),
        };
        let (input, receiver) = mpsc::channel(64);
        let (close, closed) = oneshot::channel();
        let output = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&output);
        let answer = input.clone();
        let screen = Screen::new(Channel::new(move |body| {
            if let InvokeResponseBody::Raw(bytes) = body {
                if bytes.windows(4).any(|part| part == b"\x1b[6n") {
                    let _ = answer.try_send(Input::Data(b"\x1b[1;1R".to_vec()));
                }
                seen.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .extend(bytes);
            }
            Ok(())
        }));
        let state = Channel::new(|_| Ok(()));
        let task = tokio::spawn(async move {
            let connected = AtomicBool::new(false);
            let size = Size {
                columns: 80,
                rows: 24,
            };
            run(&shell, size, receiver, closed, &connected, &state, &screen).await
        });
        Running {
            task,
            input,
            close,
            output,
        }
    }

    fn text(output: &Mutex<Vec<u8>>) -> String {
        String::from_utf8_lossy(&output.lock().unwrap_or_else(PoisonError::into_inner)).into_owned()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn shell_selesai_dengan_exit_code_dan_outputnya_sampai() {
        let running = start(&["cmd.exe", "/d", "/c", "echo halo-lokal& exit /b 5"]);
        let result = tokio::time::timeout(Duration::from_secs(20), running.task).await;
        assert!(matches!(result, Ok(Ok(Ok(Some(5))))), "{result:?}");
        assert!(text(&running.output).contains("halo-lokal"));
        drop(running.close);
        drop(running.input);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ketikan_sampai_dan_tab_ditutup_menghentikan_shell() {
        let running = start(&["cmd.exe", "/d", "/q", "/k"]);
        let _ = running
            .input
            .send(Input::Data(b"echo ketik-%COLORTERM%\r".to_vec()))
            .await;
        let deadline = Instant::now() + Duration::from_secs(20);
        while !text(&running.output).contains("ketik-truecolor") && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(
            text(&running.output).contains("ketik-truecolor"),
            "{}",
            text(&running.output)
        );

        drop(running.close);
        let result = tokio::time::timeout(Duration::from_secs(10), running.task).await;
        assert!(matches!(result, Ok(Ok(Ok(None)))), "{result:?}");
    }
}
