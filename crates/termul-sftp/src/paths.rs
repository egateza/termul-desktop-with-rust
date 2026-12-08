//! Path remote selalu POSIX, dan nama dari server belum tentu aman dipakai di disk lokal.

/// `directory/name`, dengan byte nama apa adanya.
pub fn join(directory: impl AsRef<[u8]>, name: impl AsRef<[u8]>) -> Vec<u8> {
    let mut path = directory.as_ref().to_vec();
    if !path.ends_with(b"/") {
        path.push(b'/');
    }
    path.extend_from_slice(name.as_ref());
    path
}

/// Seperti [`join`], untuk path yang seluruhnya teks.
pub fn join_text(directory: &str, name: &str) -> String {
    format!("{}/{name}", directory.trim_end_matches('/'))
}

/// Folder yang memuat `path`. `path` harus absolut.
pub fn parent(path: &str) -> &str {
    match path.trim_end_matches('/').rfind('/') {
        None | Some(0) => "/",
        Some(end) => &path[..end],
    }
}

/// Path absolut ke satu file atau folder, yang boleh dihapus atau diubah. Menolak `/`, juga `..` dan `/` di akhir yang
/// membuat server mengikuti symlink.
pub fn is_entry(path: &str) -> bool {
    path.strip_prefix('/').is_some_and(|rest| {
        rest.split('/')
            .all(|part| !matches!(part, "" | "." | "..") && !part.contains('\0'))
    })
}

/// Nama yang boleh dibuat di server.
pub fn is_new_name(name: &str) -> bool {
    const MAX_BYTES: usize = 255;
    !matches!(name, "" | "." | "..")
        && name.len() <= MAX_BYTES
        && !name.chars().any(|c| c == '/' || c.is_control())
}

/// Bagian terakhir path. Kosong untuk `/`.
pub fn name(path: &str) -> &str {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
}

/// Nama dari server yang aman dipakai sebagai satu nama file lokal. `None` kalau bisa keluar dari folder tujuan, atau
/// berarti lain di Windows: `:` membuka alternate data stream, dan `NUL` atau `COM1` adalah device.
pub fn local_name(name: &str) -> Option<&str> {
    const RESERVED: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];
    let has_bad_character = name
        .chars()
        .any(|c| c.is_control() || r#"/\<>:"|?*"#.contains(c));
    // Windows membuang titik dan spasi di akhir, jadi namanya bisa berubah menjadi nama lain. Termasuk `.` dan `..`.
    if name.is_empty() || has_bad_character || name.ends_with(['.', ' ']) {
        return None;
    }
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let stem = stem.to_uppercase();
    let is_port = ["COM", "LPT"].iter().any(|port| {
        stem.strip_prefix(port).is_some_and(|number| {
            let mut characters = number.chars();
            matches!(characters.next(), Some('0'..='9' | '¹' | '²' | '³'))
                && characters.next().is_none()
        })
    });
    (!is_port && !RESERVED.contains(&stem.as_str())).then_some(name)
}

/// Nama lokal untuk salinan sementara `name`. Selalu bisa dipakai: karakter lain diganti, dan ekstensinya dipertahankan
/// karena menentukan aplikasi yang membukanya.
pub fn copy_name(name: &str) -> String {
    const MAX: usize = 100;
    const MAX_EXTENSION: usize = 20;
    let is_safe = |c: char| c.is_alphanumeric() || " ._-".contains(c);
    let safe: String = name
        .chars()
        .map(|c| if is_safe(c) { c } else { '_' })
        .collect();
    let safe = safe.trim_end_matches(['.', ' ']);
    let count = safe.chars().count();
    let mut short = safe.to_owned();
    if count > MAX {
        let extension = safe.rfind('.').map_or("", |dot| &safe[dot..]);
        let extension = if extension.chars().count() > MAX_EXTENSION {
            ""
        } else {
            extension
        };
        short = safe
            .chars()
            .take(MAX - extension.chars().count())
            .chain(extension.chars())
            .collect();
        short.truncate(short.trim_end_matches(['.', ' ']).len());
    }
    if local_name(&short).is_some() {
        short
    } else {
        format!("_{short}")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn nama_salinan_selalu_aman_dan_ekstensinya_tetap() {
        for (name, expected) in [
            ("nginx.conf", "nginx.conf"),
            (".env", ".env"),
            ("a b.log", "a b.log"),
            ("a:b\"c|d.yml", "a_b_c_d.yml"),
            ("..", "_"),
            ("", "_"),
            ("nul.txt", "_nul.txt"),
            ("foto\u{202e}gpj.exe", "foto_gpj.exe"),
            ("a.exe. ", "a.exe"),
        ] {
            assert_eq!(copy_name(name), expected, "{name:?}");
        }
        let long = copy_name(&format!("{}.conf", "é".repeat(250)));
        assert!(long.ends_with("é.conf") && long.chars().count() == 100);
        assert_eq!(copy_name(&format!("a.{}", "b".repeat(200))).len(), 100);
    }

    use super::*;

    #[test]
    fn menyambung_dan_mengambil_nama() {
        assert_eq!(join("/", "a"), b"/a");
        assert_eq!(join("/srv", "a b"), b"/srv/a b");
        assert_eq!(join("/srv/", b"\xff"), b"/srv/\xff");
        assert_eq!(name("/srv/a/"), "a");
        assert_eq!(name("/"), "");
        assert_eq!(join_text("/", "a"), "/a");
        assert_eq!(join_text("/srv", "a"), "/srv/a");
        for (path, expected) in [
            ("/a", "/"),
            ("/", "/"),
            ("/srv/a", "/srv"),
            ("/srv/a/", "/srv"),
        ] {
            assert_eq!(parent(path), expected, "{path}");
        }
    }

    #[test]
    fn hanya_path_yang_jelas_boleh_diubah() {
        for bad in [
            "", "/", "//", "a", "~/a", "/a/", "/a//b", "/a/..", "/../a", "/a/./b", "/a\0b",
        ] {
            assert!(!is_entry(bad), "{bad:?}");
        }
        for good in ["/a", "/srv/..a", "/srv/a b\n", "/srv/..."] {
            assert!(is_entry(good), "{good:?}");
        }
    }

    #[test]
    fn nama_baru_di_server() {
        let long = "a".repeat(256);
        for bad in ["", ".", "..", "a/b", "a\nb", "a\0", long.as_str()] {
            assert!(!is_new_name(bad), "{bad:?}");
        }
        for good in ["a", ".env", "a:b", "nul", " a", "日本"] {
            assert!(is_new_name(good), "{good:?}");
        }
    }

    #[test]
    fn nama_yang_berbahaya_di_disk_lokal_ditolak() {
        for bad in [
            "", ".", "..", "../a", r"..\a", r"C:\a", "a:b", "a/b", "a\0b", "a\nb", "a?", "a.",
            "a ", "NUL", "nul.txt", "Com1", "lpt9.log", "COM¹", "CON .txt", "conin$",
        ] {
            assert_eq!(local_name(bad), None, "{bad:?}");
        }
        for good in [
            "a.txt",
            ".env",
            "a b",
            "COM",
            "COM10",
            "console",
            "null",
            "..a",
            "日本.log",
        ] {
            assert_eq!(local_name(good), Some(good));
        }
    }
}
