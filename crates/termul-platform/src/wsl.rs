//! Daftar distro WSL untuk terminal lokal. Hanya membaca daftar; distro dijalankan dan dihentikan WSL sendiri.

use std::time::Duration;
#[cfg(windows)]
use std::time::Instant;

/// `wsl.exe` yang tidak menjawab (misalnya layanannya macet) tidak boleh menahan daftar terminal lokal.
#[cfg_attr(not(windows), allow(dead_code))]
const TIMEOUT: Duration = Duration::from_secs(15);

/// Output mentah `wsl.exe --list --quiet`, atau `None` kalau WSL tidak ada, belum punya distro (keduanya keluar dengan
/// kode bukan 0), terlalu lama, atau bukan Windows. Blocking.
pub fn list_output() -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        windows_impl::list_output()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
mod windows_impl {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};

    use super::{Duration, Instant, TIMEOUT};

    /// TermUL aplikasi GUI: tanpa flag ini `wsl.exe` membuka window konsol sebentar.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn list_output() -> Option<Vec<u8>> {
        let root = std::env::var_os("SystemRoot")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        let wsl = root.join(r"System32\wsl.exe");
        if !wsl.is_file() {
            return None;
        }
        let mut child = Command::new(wsl)
            .args(["--list", "--quiet"])
            .env("WSL_UTF8", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .ok()?;
        let mut stdout = child.stdout.take()?;
        let reader = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stdout.read_to_end(&mut bytes);
            bytes
        });
        let started = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if started.elapsed() < TIMEOUT => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        };
        let bytes = reader.join().ok()?;
        status.success().then_some(bytes)
    }
}
