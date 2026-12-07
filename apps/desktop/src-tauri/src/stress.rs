//! Generator output deras pengganti SSH, untuk menguji xterm.js di Fase 0. Dibuang setelah M2.

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use tauri::State;
use tauri::ipc::{Channel, InvokeResponseBody};

/// Byte yang boleh dikirim tanpa konfirmasi UI. Ini juga batas output yang masih tampil setelah Ctrl+C.
const MAX_IN_FLIGHT: usize = 512 * 1024;
const CHUNK: usize = 32 * 1024;
const MAX_SESSIONS: usize = 16;
const CTRL_C: char = '\u{3}';
const PROMPT: &str = "\x1b[32mtermul\x1b[0m:\x1b[34m~\x1b[0m$ ";

#[derive(Default)]
struct FlowState {
    in_flight: usize,
    running: bool,
}

/// Backpressure: pengirim berhenti saat UI tertinggal.
#[derive(Default)]
struct Flow {
    state: Mutex<FlowState>,
    changed: Condvar,
}

impl Flow {
    fn lock(&self) -> MutexGuard<'_, FlowState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `false` kalau generator sudah berjalan.
    fn start(&self) -> bool {
        !std::mem::replace(&mut self.lock().running, true)
    }

    fn stop(&self) {
        self.lock().running = false;
        self.changed.notify_all();
    }

    /// Menunggu sampai `bytes` boleh dikirim. `false` kalau generator dihentikan.
    fn reserve(&self, bytes: usize) -> bool {
        let mut state = self
            .changed
            .wait_while(self.lock(), |s| {
                s.running && s.in_flight + bytes > MAX_IN_FLIGHT
            })
            .unwrap_or_else(PoisonError::into_inner);
        if state.running {
            state.in_flight += bytes;
        }
        state.running
    }

    /// Untuk output kecil yang tidak boleh menunggu, misalnya echo.
    fn add(&self, bytes: usize) {
        self.lock().in_flight += bytes;
    }

    fn ack(&self, bytes: usize) {
        let mut state = self.lock();
        state.in_flight = state.in_flight.saturating_sub(bytes);
        self.changed.notify_all();
    }
}

struct Session {
    flow: Flow,
    output: Channel<InvokeResponseBody>,
}

impl Session {
    fn print(&self, text: &str) {
        self.flow.add(text.len());
        let _ = self
            .output
            .send(InvokeResponseBody::Raw(text.as_bytes().to_vec()));
    }

    fn flood(&self) {
        let mut line = 0;
        loop {
            let chunk = flood_chunk(&mut line);
            if !self.flow.reserve(chunk.len())
                || self.output.send(InvokeResponseBody::Raw(chunk)).is_err()
            {
                return;
            }
        }
    }
}

/// Baris mirip log server: berwarna, panjangnya bervariasi, dengan karakter lebar dan non-ASCII.
fn flood_chunk(line: &mut u64) -> Vec<u8> {
    let mut chunk = Vec::with_capacity(CHUNK + 256);
    while chunk.len() < CHUNK {
        *line += 1;
        let n = *line;
        let color = 31 + n % 6;
        let fill = "=".repeat((n * 7 % 60) as usize);
        // Menulis ke Vec tidak bisa gagal.
        let _ = write!(
            chunk,
            "\x1b[90m{n:>9}\x1b[0m \x1b[{color}mINFO\x1b[0m permintaan selesai \x1b[1m{}ms\x1b[0m ✓ 日本 {fill}\r\n",
            n * 13 % 997,
        );
    }
    chunk
}

#[derive(Default)]
pub struct Sessions(Mutex<HashMap<u32, Arc<Session>>>);

impl Sessions {
    fn lock(&self) -> MutexGuard<'_, HashMap<u32, Arc<Session>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn get(&self, id: u32) -> Result<Arc<Session>, String> {
        self.lock()
            .get(&id)
            .cloned()
            .ok_or_else(|| "Tab tidak ditemukan".to_owned())
    }
}

#[tauri::command]
pub fn stress_open(
    sessions: State<'_, Sessions>,
    id: u32,
    on_output: Channel<InvokeResponseBody>,
) -> Result<(), String> {
    let session = Arc::new(Session {
        flow: Flow::default(),
        output: on_output,
    });
    let replaced = {
        let mut sessions = sessions.lock();
        if sessions.len() >= MAX_SESSIONS && !sessions.contains_key(&id) {
            return Err(format!("Paling banyak {MAX_SESSIONS} tab"));
        }
        sessions.insert(id, Arc::clone(&session))
    };
    if let Some(old) = replaced {
        old.flow.stop();
    }
    session.print(PROMPT);
    Ok(())
}

#[tauri::command]
pub fn stress_close(sessions: State<'_, Sessions>, id: u32) {
    let removed = sessions.lock().remove(&id);
    if let Some(session) = removed {
        session.flow.stop();
    }
}

#[tauri::command]
pub fn stress_flood(sessions: State<'_, Sessions>, id: u32) -> Result<(), String> {
    let session = sessions.get(id)?;
    if session.flow.start() {
        std::thread::spawn(move || session.flood());
    }
    Ok(())
}

#[tauri::command]
pub fn stress_ack(sessions: State<'_, Sessions>, id: u32, bytes: usize) {
    // Konfirmasi terakhir bisa tiba setelah tab ditutup.
    if let Ok(session) = sessions.get(id) {
        session.flow.ack(bytes);
    }
}

#[tauri::command]
pub fn stress_input(sessions: State<'_, Sessions>, id: u32, data: String) -> Result<(), String> {
    let session = sessions.get(id)?;
    if data.contains(CTRL_C) {
        session.flow.stop();
        session.print(&format!("\x1b[0m^C\r\n{PROMPT}"));
    } else {
        session.print(&data.replace('\r', &format!("\r\n{PROMPT}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    /// Channel yang mencatat jumlah byte, tanpa webview.
    fn session() -> (Arc<Session>, mpsc::Receiver<usize>) {
        let (sender, receiver) = mpsc::channel();
        let output = Channel::new(move |body| {
            if let InvokeResponseBody::Raw(bytes) = body {
                let _ = sender.send(bytes.len());
            }
            Ok(())
        });
        let flow = Flow::default();
        (Arc::new(Session { flow, output }), receiver)
    }

    fn drain(receiver: &mpsc::Receiver<usize>) -> usize {
        let mut total = 0;
        while let Ok(bytes) = receiver.recv_timeout(Duration::from_millis(200)) {
            total += bytes;
        }
        total
    }

    #[test]
    fn generator_berhenti_saat_ui_tertinggal_lalu_lanjut_setelah_ack() {
        let (session, received) = session();
        assert!(session.flow.start());
        let worker = {
            let session = Arc::clone(&session);
            std::thread::spawn(move || session.flood())
        };

        let first = drain(&received);
        assert!(first > 0 && first <= MAX_IN_FLIGHT);

        session.flow.ack(first);
        let second = drain(&received);
        assert!(second > 0 && second <= MAX_IN_FLIGHT);

        // Generator sedang menunggu ack; Ctrl+C harus tetap menghentikannya.
        session.flow.stop();
        worker.join().unwrap();
        assert_eq!(drain(&received), 0);
    }

    #[test]
    fn generator_tidak_bisa_dimulai_dua_kali() {
        let flow = Flow::default();

        assert!(flow.start());
        assert!(!flow.start());
    }
}
