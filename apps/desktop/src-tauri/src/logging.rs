//! Log ke file dan ke panel Log. Hanya dari crate TermUL: log `russh` dan Tauri bisa memuat isi paket atau IPC.
//!
//! Yang boleh dicatat: alamat server, hasil koneksi, dan pesan error aplikasi. Secret dan isi terminal tidak pernah.

use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::panic;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use log::{Level, LevelFilter, Log, Metadata, Record};
use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;
use termul_core::AppPaths;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const MAX_SIZE: u64 = 1024 * 1024;
/// Sama dengan batas di `LogPanel.tsx`.
const MAX_ENTRIES: usize = 1000;
/// Bagian akhir file yang dibaca saat mulai, supaya catatan sebelum aplikasi ditutup atau crash ikut tampil.
const TAIL_SIZE: u64 = 128 * 1024;
/// Pesan bisa memuat teks dari server.
const MAX_TEXT: usize = 2000;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LogEntry {
    /// Urut naik selama aplikasi berjalan.
    id: u64,
    /// UTC, RFC 3339.
    time: String,
    level: &'static str,
    text: String,
}

struct Output {
    file: File,
    size: u64,
}

#[derive(Default)]
struct Inner {
    /// `None` kalau file-nya tidak bisa dibuka. Panel Log tetap terisi.
    output: Option<Output>,
    entries: VecDeque<LogEntry>,
    next_id: u64,
    panel: Option<Channel<LogEntry>>,
}

pub struct AppLog {
    path: PathBuf,
    inner: Mutex<Inner>,
}

/// Aplikasi tetap berjalan tanpa file log kalau file-nya tidak bisa dibuat.
pub fn init(dir: &Path) -> Arc<AppLog> {
    let (app_log, problem) = AppLog::open(dir);
    let app_log = Arc::new(app_log);
    match log::set_boxed_logger(Box::new(Arc::clone(&app_log))) {
        Ok(()) => log::set_max_level(LevelFilter::Info),
        Err(error) => eprintln!("Log tidak aktif: {error}"),
    }
    if let Some(error) = problem {
        log::warn!("Log tidak tersimpan ke file: {error}");
    }
    let default = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        // Hanya lokasinya: pesan panic bisa memuat data yang sedang diproses.
        if let Some(location) = info.location() {
            log::error!("Panic di {location}");
        }
        default(info);
    }));
    app_log
}

/// Catatan yang sudah ada. Yang baru menyusul lewat `on_entry`.
#[tauri::command]
pub fn log_state(log: State<'_, Arc<AppLog>>, on_entry: Channel<LogEntry>) -> Vec<LogEntry> {
    log.subscribe(on_entry)
}

#[tauri::command(async)]
pub fn log_open_folder(paths: State<'_, AppPaths>) -> Result<(), String> {
    termul_platform::folder::open(&paths.log_dir())
        .map_err(|error| format!("Folder log tidak bisa dibuka: {error}"))
}

impl AppLog {
    fn open(dir: &Path) -> (Self, Option<io::Error>) {
        let path = dir.join("termul.log");
        let mut inner = Inner::default();
        let opened = fs::create_dir_all(dir).and_then(|()| Output::open(&path));
        let problem = match opened {
            Ok(output) => {
                inner.output = Some(output);
                // Tanpa catatan lama pun log tetap berguna.
                for (time, level, text) in read_tail(&path).unwrap_or_default() {
                    inner.remember(time, level, text);
                }
                None
            }
            Err(error) => Some(error),
        };
        let inner = Mutex::new(inner);
        (Self { path, inner }, problem)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Dalam satu lock, supaya tidak ada catatan yang terlewat di antara daftar awal dan channel.
    fn subscribe(&self, panel: Channel<LogEntry>) -> Vec<LogEntry> {
        let mut inner = self.lock();
        inner.panel = Some(panel);
        inner.entries.iter().cloned().collect()
    }
}

impl Inner {
    fn remember(&mut self, time: String, level: Level, text: String) -> LogEntry {
        let entry = LogEntry {
            id: self.next_id,
            time,
            level: level.as_str(),
            text,
        };
        self.next_id += 1;
        if self.entries.len() == MAX_ENTRIES {
            self.entries.pop_front();
        }
        self.entries.push_back(entry.clone());
        entry
    }
}

impl Output {
    fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let size = file.metadata()?.len();
        Ok(Self { file, size })
    }

    fn write(&mut self, path: &Path, line: &str) -> io::Result<()> {
        if self.size >= MAX_SIZE {
            // Kalau rename gagal, misalnya file sedang dibuka program lain, log diteruskan di file yang sama.
            let _ = fs::rename(path, path.with_extension("lama.log"));
            *self = Self::open(path)?;
        }
        self.file.write_all(line.as_bytes())?;
        self.size += line.len() as u64;
        Ok(())
    }
}

fn read_tail(path: &Path) -> io::Result<Vec<(String, Level, String)>> {
    let mut file = File::open(path)?;
    let start = file.metadata()?.len().saturating_sub(TAIL_SIZE);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(TAIL_SIZE).read_to_end(&mut bytes)?;
    // Baris pertama yang terpotong tidak lolos parse_line.
    let content = String::from_utf8_lossy(&bytes);
    Ok(content.lines().filter_map(parse_line).collect())
}

fn parse_line(line: &str) -> Option<(String, Level, String)> {
    let mut parts = line.splitn(3, ' ');
    let (time, level, text) = (parts.next()?, parts.next()?, parts.next()?);
    OffsetDateTime::parse(time, &Rfc3339).ok()?;
    Some((time.to_owned(), level.parse().ok()?, text.to_owned()))
}

impl Log for AppLog {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target().starts_with("termul")
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let time = OffsetDateTime::now_utc().replace_nanosecond(0);
        let time = time.ok().and_then(|time| time.format(&Rfc3339).ok());
        let time = time.unwrap_or_default();
        // Karakter kontrol dibuang supaya nama dari luar tidak bisa memalsukan baris log.
        let text: String = record.args().to_string().chars().take(MAX_TEXT).collect();
        let text = text.replace(char::is_control, "?");
        let line = format!("{time} {} {text}\n", record.level());

        let mut inner = self.lock();
        if let Some(output) = &mut inner.output {
            // Tidak ada tempat lain untuk melaporkan kegagalan menulis log.
            let _ = output.write(&self.path, &line);
        }
        let entry = inner.remember(time, record.level(), text);
        // Dikirim di dalam lock supaya urut. Channel hanya mengantre ke webview.
        if let Some(panel) = &inner.panel
            && panel.send(entry).is_err()
        {
            inner.panel = None;
        }
    }

    fn flush(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(dir: &Path) -> AppLog {
        let (log, problem) = AppLog::open(dir);
        assert!(problem.is_none(), "{problem:?}");
        log
    }

    fn record(log: &AppLog, target: &str, text: &str) {
        log.log(
            &Record::builder()
                .target(target)
                .level(Level::Info)
                .args(format_args!("{text}"))
                .build(),
        );
    }

    fn texts(log: &AppLog) -> Vec<String> {
        let inner = log.lock();
        inner.entries.iter().map(|e| e.text.clone()).collect()
    }

    #[test]
    fn hanya_crate_termul_dan_satu_baris_per_catatan() {
        let dir = tempfile::tempdir().unwrap();
        let log = open(dir.path());

        record(&log, "russh::client", "isi paket");
        record(&log, "termul_desktop::ssh", "host\r\npalsu\u{1b}[0m");

        let content = fs::read_to_string(dir.path().join("termul.log")).unwrap();
        assert!(content.ends_with("Z INFO host??palsu?[0m\n"), "{content}");
        assert_eq!(content.lines().count(), 1);
        assert_eq!(texts(&log), ["host??palsu?[0m"]);
    }

    #[test]
    fn catatan_sebelum_aplikasi_dibuka_ulang_ikut_tampil() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("termul.log");
        let filler = "x".repeat(TAIL_SIZE as usize);
        let lines = "2026-12-08T01:02:03Z ERROR Panic di a.rs:1:2\nbukan baris log\n";
        fs::write(
            &path,
            format!("2026-12-08T01:02:02Z INFO {filler}\n{lines}"),
        )
        .unwrap();

        let log = open(dir.path());
        record(&log, "termul", "baru");

        let entries: Vec<_> = log.lock().entries.iter().cloned().collect();
        let lama = LogEntry {
            id: 0,
            time: "2026-12-08T01:02:03Z".to_owned(),
            level: "ERROR",
            text: "Panic di a.rs:1:2".to_owned(),
        };
        assert_eq!(entries[0], lama);
        assert_eq!((entries[1].id, entries[1].text.as_str()), (1, "baru"));
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn jumlah_dan_panjang_catatan_di_memori_dibatasi() {
        let dir = tempfile::tempdir().unwrap();
        let log = open(dir.path());

        for number in 0..=MAX_ENTRIES {
            record(&log, "termul", &number.to_string());
        }
        assert_eq!(texts(&log).len(), MAX_ENTRIES);
        assert_eq!(texts(&log)[0], "1");

        record(&log, "termul", &"é".repeat(MAX_TEXT + 1));
        assert_eq!(texts(&log)[MAX_ENTRIES - 1].chars().count(), MAX_TEXT);
    }

    #[test]
    fn panel_menerima_catatan_baru_setelah_daftar_awal() {
        let dir = tempfile::tempdir().unwrap();
        let log = open(dir.path());
        record(&log, "termul", "awal");

        let sent = Arc::new(Mutex::new(Vec::new()));
        let received = Arc::clone(&sent);
        let panel = Channel::new(move |body| {
            received
                .lock()
                .unwrap()
                .push(body.deserialize::<serde_json::Value>()?);
            Ok(())
        });
        assert_eq!(log.subscribe(panel).len(), 1);
        record(&log, "termul", "susulan");

        let sent = sent.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0]["id"], 1);
        assert_eq!(sent[0]["text"], "susulan");
    }

    #[test]
    fn tanpa_file_pun_catatan_tetap_ada_di_memori() {
        let dir = tempfile::tempdir().unwrap();
        let blocked = dir.path().join("file");
        fs::write(&blocked, "").unwrap();

        let (log, problem) = AppLog::open(&blocked);
        record(&log, "termul", "tetap tercatat");

        assert!(problem.is_some());
        assert_eq!(texts(&log), ["tetap tercatat"]);
    }

    #[test]
    fn file_yang_penuh_diganti_dan_satu_yang_lama_disimpan() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("termul.log");
        fs::write(&path, vec![b'x'; MAX_SIZE as usize]).unwrap();
        let log = open(dir.path());

        record(&log, "termul", "baru");

        assert!(fs::read_to_string(&path).unwrap().ends_with("baru\n"));
        assert!(fs::metadata(&path).unwrap().len() < 100);
        let old = fs::metadata(dir.path().join("termul.lama.log")).unwrap();
        assert_eq!(old.len(), MAX_SIZE);
    }
}
