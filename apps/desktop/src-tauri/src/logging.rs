//! Log ke file. Hanya dari crate TermUL: log `russh` dan Tauri bisa memuat isi paket atau IPC.
//!
//! Yang boleh dicatat: alamat server, hasil koneksi, dan pesan error aplikasi. Secret dan isi terminal tidak pernah.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::panic;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use log::{LevelFilter, Log, Metadata, Record};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const MAX_SIZE: u64 = 1024 * 1024;

struct Output {
    file: File,
    size: u64,
}

struct FileLog {
    path: PathBuf,
    output: Mutex<Output>,
}

/// Aplikasi tetap berjalan tanpa log kalau file-nya tidak bisa dibuat.
pub fn init(dir: &Path) {
    let installed = FileLog::open(dir)
        .map_err(|error| error.to_string())
        .and_then(|log| log::set_boxed_logger(Box::new(log)).map_err(|error| error.to_string()));
    match installed {
        Ok(()) => log::set_max_level(LevelFilter::Info),
        Err(error) => eprintln!("Log tidak aktif: {error}"),
    }
    let default = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        // Hanya lokasinya: pesan panic bisa memuat data yang sedang diproses.
        if let Some(location) = info.location() {
            log::error!("Panic di {location}");
        }
        default(info);
    }));
}

impl FileLog {
    fn open(dir: &Path) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let path = dir.join("termul.log");
        Ok(Self {
            output: Mutex::new(Output::open(&path)?),
            path,
        })
    }

    fn write(&self, line: &str) -> io::Result<()> {
        let mut output = self.output.lock().unwrap_or_else(PoisonError::into_inner);
        if output.size >= MAX_SIZE {
            // Kalau rename gagal, misalnya file sedang dibuka program lain, log diteruskan di file yang sama.
            let _ = fs::rename(&self.path, self.path.with_extension("lama.log"));
            *output = Output::open(&self.path)?;
        }
        output.file.write_all(line.as_bytes())?;
        output.size += line.len() as u64;
        Ok(())
    }
}

impl Output {
    fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let size = file.metadata()?.len();
        Ok(Self { file, size })
    }
}

impl Log for FileLog {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target().starts_with("termul")
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let time = OffsetDateTime::now_utc().replace_nanosecond(0);
        let time = time.ok().and_then(|time| time.format(&Rfc3339).ok());
        // Karakter kontrol dibuang supaya nama dari luar tidak bisa memalsukan baris log.
        let text = record.args().to_string().replace(char::is_control, "?");
        let line = format!("{} {} {text}\n", time.unwrap_or_default(), record.level());
        // Tidak ada tempat lain untuk melaporkan kegagalan menulis log.
        let _ = self.write(&line);
    }

    fn flush(&self) {}
}

#[cfg(test)]
mod tests {
    use log::Level;

    use super::*;

    fn record(log: &FileLog, target: &str, text: &str) {
        log.log(
            &Record::builder()
                .target(target)
                .level(Level::Info)
                .args(format_args!("{text}"))
                .build(),
        );
    }

    #[test]
    fn hanya_crate_termul_dan_satu_baris_per_catatan() {
        let dir = tempfile::tempdir().unwrap();
        let log = FileLog::open(dir.path()).unwrap();

        record(&log, "russh::client", "isi paket");
        record(&log, "termul_desktop::ssh", "host\r\npalsu\u{1b}[0m");

        let content = fs::read_to_string(dir.path().join("termul.log")).unwrap();
        assert!(content.ends_with("Z INFO host??palsu?[0m\n"), "{content}");
        assert_eq!(content.lines().count(), 1);
    }

    #[test]
    fn file_yang_penuh_diganti_dan_satu_yang_lama_disimpan() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("termul.log");
        fs::write(&path, vec![b'x'; MAX_SIZE as usize]).unwrap();
        let log = FileLog::open(dir.path()).unwrap();

        record(&log, "termul", "baru");

        assert!(fs::read_to_string(&path).unwrap().ends_with("baru\n"));
        assert!(fs::metadata(&path).unwrap().len() < 100);
        let old = fs::metadata(dir.path().join("termul.lama.log")).unwrap();
        assert_eq!(old.len(), MAX_SIZE);
    }
}
