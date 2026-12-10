//! Mengubah isi server: folder baru, ganti nama, izin, dan hapus. Pemanggil sudah meminta persetujuan user.

use futures_util::{StreamExt, TryStreamExt, stream};
use russh_sftp::client::error::Error as ProtocolError;
use russh_sftp::protocol::{FileAttributes, StatusCode};

use crate::{MAX_DEPTH, Sftp, SftpError, paths};

const REMOVALS_AT_ONCE: usize = 32;

struct Folder {
    path: Vec<u8>,
    depth: usize,
    /// Isinya sudah dihapus, jadi tinggal foldernya.
    emptied: bool,
}

impl Sftp {
    /// Folder `name` di dalam `directory`.
    pub async fn make_directory(&self, directory: &str, name: &str) -> Result<(), SftpError> {
        let path = new_path(directory, name)?;
        self.require_free(&path).await?;
        let made = self.0.mkdir(path.as_str(), FileAttributes::empty()).await;
        made.map(drop).map_err(|error| SftpError::new(error, &path))
    }

    /// Mengganti nama di folder yang sama. Tidak pernah menimpa.
    pub async fn rename(&self, path: &str, name: &str) -> Result<(), SftpError> {
        require_entry(path)?;
        let target = new_path(paths::parent(path), name)?;
        self.require_free(&target).await?;
        let renamed = self.0.rename(path, target.as_str()).await;
        renamed
            .map(drop)
            .map_err(|error| SftpError::new(error, path))
    }

    /// Mengganti bit izin. Symlink diikuti, dan isi folder tidak ikut berubah.
    pub async fn set_mode(&self, path: &str, mode: u32) -> Result<(), SftpError> {
        require_entry(path)?;
        let attributes = FileAttributes {
            permissions: Some(mode & 0o7777),
            ..FileAttributes::empty()
        };
        let changed = self.0.setstat(path, attributes).await;
        changed
            .map(drop)
            .map_err(|error| SftpError::new(error, path))
    }

    /// Menghapus file, symlink, atau folder beserta isinya. Symlink tidak pernah diikuti. Berhenti di kegagalan pertama;
    /// yang sudah terhapus tidak kembali. `progress` menerima jumlah yang sudah dihapus.
    pub async fn delete(
        &self,
        sources: &[String],
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<u64, SftpError> {
        // Semua diperiksa sebelum ada yang dihapus.
        for path in sources {
            require_entry(path)?;
        }
        let mut done = 0;
        for path in sources {
            let found = self.0.lstat(path.as_str()).await;
            let attributes = found.map_err(|error| SftpError::new(error, path))?.attrs;
            if attributes.is_dir() {
                self.delete_tree(path, &mut done, progress).await?;
            } else {
                let removed = self.0.remove(path.as_str()).await;
                removed.map_err(|error| SftpError::new(error, path))?;
                done += 1;
                progress(done);
            }
        }
        Ok(done)
    }

    async fn delete_tree(
        &self,
        root: &str,
        done: &mut u64,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<(), SftpError> {
        let mut pending = vec![Folder {
            path: root.as_bytes().to_vec(),
            depth: 0,
            emptied: false,
        }];
        while let Some(folder) = pending.pop() {
            let failed = |error, path: &[u8]| SftpError::new(error, &String::from_utf8_lossy(path));
            if folder.emptied {
                let removed = self.0.rmdir(&folder.path).await;
                removed.map_err(|error| failed(error, &folder.path))?;
                *done += 1;
                progress(*done);
                continue;
            }
            if folder.depth > MAX_DEPTH {
                let path = String::from_utf8_lossy(&folder.path).into_owned();
                return Err(SftpError::TooLarge(path));
            }
            let (children, truncated) = self.read_directory(&folder.path).await?;
            let (folders, files): (Vec<_>, Vec<_>) = children
                .into_iter()
                .map(|child| {
                    let path = paths::join(&folder.path, &child.filename);
                    (path, child.attrs.is_dir())
                })
                .partition(|(_, is_folder)| *is_folder);
            let mut removals = stream::iter(files)
                .map(|(path, _)| async move {
                    let removed = self.0.remove(&path).await;
                    removed.map_err(|error| failed(error, &path))
                })
                .buffer_unordered(REMOVALS_AT_ONCE);
            while removals.try_next().await?.is_some() {
                *done += 1;
                progress(*done);
            }
            drop(removals);
            let depth = folder.depth + 1;
            // Folder yang isinya belum terbaca semua dibaca lagi setelah bagian ini terhapus.
            pending.push(Folder {
                emptied: !truncated,
                ..folder
            });
            pending.extend(folders.into_iter().map(|(path, _)| Folder {
                path,
                depth,
                emptied: false,
            }));
        }
        Ok(())
    }

    async fn require_free(&self, path: &str) -> Result<(), SftpError> {
        match self.0.lstat(path).await {
            Ok(_) => Err(SftpError::Exists(path.to_owned())),
            Err(ProtocolError::Status(status)) if status.status_code == StatusCode::NoSuchFile => {
                Ok(())
            }
            Err(error) => Err(SftpError::new(error, path)),
        }
    }
}

pub(crate) fn require_entry(path: &str) -> Result<(), SftpError> {
    if paths::is_entry(path) {
        Ok(())
    } else {
        Err(SftpError::RemoteName(path.to_owned()))
    }
}

pub(crate) fn new_path(directory: &str, name: &str) -> Result<String, SftpError> {
    if !directory.starts_with('/') || !paths::is_new_name(name) {
        return Err(SftpError::RemoteName(name.to_owned()));
    }
    Ok(paths::join_text(directory, name))
}
