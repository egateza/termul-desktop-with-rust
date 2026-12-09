//! PTY lokal untuk terminal lokal: ConPTY di Windows, `forkpty` di macOS dan Linux. Membungkus `portable-pty`, yang
//! rilis terakhirnya Feb 2025, supaya bisa diganti tanpa mengubah pemakainya.

use std::io::{Read, Write};
use std::path::Path;

use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize};

#[derive(Debug, thiserror::Error)]
pub enum PtyError {
    #[error("Perintah kosong")]
    Empty,
    #[error("{0}")]
    Failed(String),
}

fn failed(error: impl std::fmt::Display) -> PtyError {
    PtyError::Failed(error.to_string())
}

/// Ukuran PTY. Nilai di luar batas `u16` dibatasi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub columns: u32,
    pub rows: u32,
}

impl Size {
    fn native(self) -> PtySize {
        let side = |value: u32| u16::try_from(value.max(1)).unwrap_or(u16::MAX);
        PtySize {
            rows: side(self.rows),
            cols: side(self.columns),
            pixel_width: 0,
            pixel_height: 0,
        }
    }
}

/// Proses di PTY. Bagiannya dipisah supaya bisa dipegang thread yang berbeda.
pub struct Spawned {
    /// Output proses. Berakhir (EOF) setelah `Control` di-drop atau semua proses di PTY selesai.
    pub output: Box<dyn Read + Send>,
    pub input: Box<dyn Write + Send>,
    pub control: Control,
    pub process: Process,
    pub killer: Killer,
}

/// Mengatur PTY. Men-drop nilai ini menutup PTY: di Windows, proses yang masih terpasang di konsolnya ikut ditutup.
pub struct Control(Box<dyn MasterPty + Send>);

impl Control {
    pub fn resize(&self, size: Size) -> Result<(), PtyError> {
        self.0.resize(size.native()).map_err(failed)
    }
}

pub struct Process(Box<dyn portable_pty::Child + Send + Sync>);

impl Process {
    /// Menunggu proses selesai dan mengembalikan exit code-nya. Blocking.
    pub fn wait(mut self) -> Result<u32, PtyError> {
        self.0
            .wait()
            .map(|status| status.exit_code())
            .map_err(failed)
    }
}

pub struct Killer(Box<dyn ChildKiller + Send + Sync>);

impl Killer {
    /// Menghentikan proses utamanya. Proses lain di PTY berhenti saat `Control` di-drop.
    pub fn kill(&mut self) {
        // Gagal kalau prosesnya sudah selesai.
        let _ = self.0.kill();
    }
}

/// Menjalankan `command` (program beserta argumennya) di PTY baru. Environment diwarisi dari TermUL, ditambah `extra`.
pub fn spawn(
    command: &[String],
    directory: &Path,
    extra: &[(String, String)],
    size: Size,
) -> Result<Spawned, PtyError> {
    let (program, args) = command.split_first().ok_or(PtyError::Empty)?;
    let pair = portable_pty::native_pty_system()
        .openpty(size.native())
        .map_err(failed)?;
    let mut builder = CommandBuilder::new(program);
    builder.args(args);
    builder.cwd(directory);
    for (name, value) in extra {
        builder.env(name, value);
    }
    let child = pair.slave.spawn_command(builder).map_err(failed)?;
    // Slave yang masih dipegang menahan PTY tetap terbuka setelah master di-drop.
    drop(pair.slave);
    let output = pair.master.try_clone_reader().map_err(failed)?;
    let input = pair.master.take_writer().map_err(failed)?;
    Ok(Spawned {
        output,
        input,
        killer: Killer(child.clone_killer()),
        process: Process(child),
        control: Control(pair.master),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Membaca semua output sambil menjawab pertanyaan posisi kursor (`ESC[6n`) seperti terminal: ConPTY menunggu
    /// jawabannya sebelum menjalankan proses.
    fn read_all(mut output: Box<dyn Read + Send>, mut input: Box<dyn Write + Send>) -> String {
        let mut text = Vec::new();
        let mut buffer = [0; 4096];
        while let Ok(read) = output.read(&mut buffer) {
            if read == 0 {
                break;
            }
            if buffer[..read].windows(4).any(|part| part == b"\x1b[6n") {
                let _ = input.write_all(b"\x1b[1;1R");
            }
            text.extend_from_slice(&buffer[..read]);
        }
        String::from_utf8_lossy(&text).into_owned()
    }

    #[cfg(windows)]
    fn echo_variable(code: u32) -> Vec<String> {
        let script = format!("echo nilai=%TERMUL_PTY_TEST%& exit /b {code}");
        vec!["cmd.exe".into(), "/d".into(), "/c".into(), script]
    }

    #[cfg(not(windows))]
    fn echo_variable(code: u32) -> Vec<String> {
        let script = format!("echo nilai=$TERMUL_PTY_TEST; exit {code}");
        vec!["/bin/sh".into(), "-c".into(), script]
    }

    #[test]
    fn output_environment_dan_exit_code_proses() {
        let extra = [("TERMUL_PTY_TEST".to_owned(), "halo-pty".to_owned())];
        let size = Size {
            columns: 80,
            rows: 24,
        };
        let spawned = spawn(&echo_variable(3), &std::env::temp_dir(), &extra, size);
        let Ok(Spawned {
            output,
            input,
            control,
            process,
            killer: _,
        }) = spawned
        else {
            panic!("PTY gagal dibuat");
        };
        let reader = std::thread::spawn(move || read_all(output, input));
        assert_eq!(process.wait().ok(), Some(3));
        // Seperti pemakainya: PTY ditutup setelah proses selesai, supaya output berakhir.
        drop(control);
        let text = reader.join().unwrap_or_default();
        assert!(text.contains("nilai=halo-pty"), "{text:?}");
    }

    #[test]
    fn perintah_kosong_ditolak() {
        assert!(matches!(
            spawn(
                &[],
                Path::new("."),
                &[],
                Size {
                    columns: 80,
                    rows: 24
                }
            ),
            Err(PtyError::Empty)
        ));
    }

    #[test]
    fn ukuran_dibatasi() {
        let native = Size {
            columns: 0,
            rows: 100_000,
        }
        .native();
        assert_eq!((native.cols, native.rows), (1, u16::MAX));
    }
}
