//! Penulisan file data.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

/// Menulis lewat file sementara lalu rename, supaya file lama tetap utuh kalau prosesnya terputus di tengah.
/// Folder induk dibuat kalau belum ada. Pemanggil memastikan tidak ada dua penulis untuk file yang sama.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    };
    fs::create_dir_all(parent)?;
    let mut temp_name = OsString::from(".");
    temp_name.push(name);
    temp_name.push(".tmp");
    let temp = parent.join(temp_name);

    let written = File::create(&temp)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temp, path));
    if written.is_err() {
        // Yang dilaporkan penyebab aslinya, bukan kegagalan bersih-bersih.
        let _ = fs::remove_file(&temp);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mengganti_isi_tanpa_menyisakan_file_sementara() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("baru").join("a.json");

        write_atomic(&path, b"satu").unwrap();
        write_atomic(&path, b"dua").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"dua");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }
}
