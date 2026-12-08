//! Daftar editor pilihan user, seperti di versi Java: editor untuk sebuah file adalah yang pertama dengan mask cocok.

use serde::{Deserialize, Serialize};

/// Penanda path file di argumen. Tanpa penanda ini, path ditambahkan di akhir.
pub const FILE_PLACEHOLDER: &str = "{file}";
/// Mask yang cocok dengan semua file.
pub const ALL: &str = "*.*";
pub const MAX_EDITORS: usize = 32;
const MAX_NAME: usize = 60;
const MAX_MASK: usize = 300;
const MAX_ARGUMENTS: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Editor {
    pub name: String,
    /// Path program. Hanya dari dialog native, lalu disetujui user.
    pub program: String,
    /// Argumen tambahan, misalnya `-n {file}`. Kosong = hanya path file.
    #[serde(default)]
    pub arguments: String,
    /// Pola nama file dipisah `;` atau `,`, dengan `*` dan `?`. Huruf besar dan kecil sama.
    #[serde(default = "all")]
    pub mask: String,
}

fn all() -> String {
    ALL.to_owned()
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum EditorError {
    #[error("Nama editor wajib diisi, paling panjang {MAX_NAME} karakter")]
    Name,
    #[error("Nama editor {0} sudah dipakai")]
    NameTaken(String),
    #[error("Mask {0} tidak valid")]
    Mask(String),
    #[error("Argumen {0} tidak valid: tanda kutipnya tidak berpasangan atau terlalu panjang")]
    Arguments(String),
    #[error("Paling banyak {MAX_EDITORS} editor")]
    TooMany,
}

impl Editor {
    pub fn matches(&self, file_name: &str) -> bool {
        let name = file_name.to_lowercase();
        masks(&self.mask).any(|mask| mask == "*" || mask == ALL || glob(&mask, &name))
    }

    /// Argumen untuk program, dengan `file` sebagai path file.
    pub fn arguments_for(&self, file: &str) -> Vec<String> {
        let mut tokens = tokenize(&self.arguments).unwrap_or_default();
        let mut replaced = false;
        for token in &mut tokens {
            if token.contains(FILE_PLACEHOLDER) {
                *token = token.replace(FILE_PLACEHOLDER, file);
                replaced = true;
            }
        }
        if !replaced {
            tokens.push(file.to_owned());
        }
        tokens
    }

    /// Nama, mask, dan argumen dirapikan. Program diperiksa pemanggil, karena butuh disk.
    pub fn normalized(self) -> Result<Self, EditorError> {
        let name = self.name.trim().to_owned();
        if name.is_empty() || name.chars().count() > MAX_NAME || name.chars().any(char::is_control)
        {
            return Err(EditorError::Name);
        }
        let mask = self.mask.trim();
        let mask = if mask.is_empty() { ALL } else { mask }.to_owned();
        if mask.len() > MAX_MASK
            || masks(&mask).next().is_none()
            || mask.chars().any(char::is_control)
        {
            return Err(EditorError::Mask(mask));
        }
        let arguments = self.arguments.trim().to_owned();
        if arguments.len() > MAX_ARGUMENTS
            || arguments.chars().any(char::is_control)
            || tokenize(&arguments).is_none()
        {
            return Err(EditorError::Arguments(arguments));
        }
        Ok(Self {
            name,
            program: self.program.trim().to_owned(),
            arguments,
            mask,
        })
    }
}

/// Merapikan seluruh daftar, termasuk nama yang tidak boleh kembar.
pub fn normalize(editors: Vec<Editor>) -> Result<Vec<Editor>, EditorError> {
    if editors.len() > MAX_EDITORS {
        return Err(EditorError::TooMany);
    }
    let mut result: Vec<Editor> = Vec::with_capacity(editors.len());
    for editor in editors {
        let editor = editor.normalized()?;
        if result
            .iter()
            .any(|other| other.name.to_lowercase() == editor.name.to_lowercase())
        {
            return Err(EditorError::NameTaken(editor.name));
        }
        result.push(editor);
    }
    Ok(result)
}

/// Editor pertama yang mask-nya cocok.
pub fn for_file<'a>(editors: &'a [Editor], file_name: &str) -> Option<&'a Editor> {
    editors.iter().find(|editor| editor.matches(file_name))
}

fn masks(mask: &str) -> impl Iterator<Item = String> + '_ {
    mask.split([';', ','])
        .map(|part| part.trim().to_lowercase())
        .filter(|part| !part.is_empty())
}

/// `*` sebanyak apa pun, `?` satu karakter.
fn glob(pattern: &str, text: &str) -> bool {
    let (pattern, text): (Vec<char>, Vec<char>) =
        (pattern.chars().collect(), text.chars().collect());
    let (mut p, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        match pattern.get(p) {
            Some('*') => {
                star = Some((p, t));
                p += 1;
            }
            Some(&c) if c == '?' || c == text[t] => {
                p += 1;
                t += 1;
            }
            _ => match star {
                Some((star_p, star_t)) => {
                    p = star_p + 1;
                    t = star_t + 1;
                    star = Some((star_p, star_t + 1));
                }
                None => return false,
            },
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}

/// Dipisah spasi; teks di antara tanda kutip ganda menjadi satu argumen. `None` kalau kutipnya tidak berpasangan.
fn tokenize(text: &str) -> Option<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let (mut quoted, mut started) = (false, false);
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    tokens.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            c => {
                current.push(c);
                started = true;
            }
        }
    }
    if quoted {
        return None;
    }
    if started {
        tokens.push(current);
    }
    Some(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor(name: &str, mask: &str, arguments: &str) -> Editor {
        Editor {
            name: name.to_owned(),
            program: r"C:\e.exe".to_owned(),
            arguments: arguments.to_owned(),
            mask: mask.to_owned(),
        }
    }

    #[test]
    fn mask_seperti_versi_java() {
        let php = editor("PHP", "*.php; *.HTML ,config.?", "");
        for name in ["index.php", "A.PHP", "x.html", "config.1"] {
            assert!(php.matches(name), "{name}");
        }
        for name in ["index.phpx", "php", "config.12"] {
            assert!(!php.matches(name), "{name}");
        }
        let all = editor("Semua", ALL, "");
        assert!(all.matches("Makefile") && all.matches(".env"));
        let list = [php.clone(), all.clone()];
        assert_eq!(for_file(&list, "a.php"), Some(&php));
        assert_eq!(for_file(&list, "a.txt"), Some(&all));
    }

    #[test]
    fn argumen_tanpa_shell() {
        let file = r"C:\salinan\a b.php";
        assert_eq!(editor("a", ALL, "").arguments_for(file), [file]);
        assert_eq!(
            editor("a", ALL, "-n --wait").arguments_for(file),
            ["-n", "--wait", file]
        );
        assert_eq!(
            editor("a", ALL, r#""--goto={file}" -x"#).arguments_for(file),
            [format!("--goto={file}"), "-x".to_owned()]
        );
        // Karakter shell tidak berarti apa-apa: semuanya diteruskan apa adanya ke satu program.
        assert_eq!(
            editor("a", ALL, "& calc | x").arguments_for("f"),
            ["&", "calc", "|", "x", "f"]
        );
    }

    #[test]
    fn daftar_dirapikan_dan_diperiksa() {
        let list = normalize(vec![editor(" Code ", " ", " -n ")]).unwrap();
        assert_eq!(
            list,
            [Editor {
                name: "Code".into(),
                program: r"C:\e.exe".into(),
                arguments: "-n".into(),
                mask: ALL.into()
            }]
        );
        assert_eq!(normalize(vec![editor("", ALL, "")]), Err(EditorError::Name));
        assert_eq!(
            normalize(vec![editor("a", ALL, ""), editor("A", ALL, "")]),
            Err(EditorError::NameTaken("A".into()))
        );
        assert!(matches!(
            normalize(vec![editor("a", ALL, "\"x")]),
            Err(EditorError::Arguments(_))
        ));
        assert!(matches!(
            normalize(vec![editor("a", ";,", "")]),
            Err(EditorError::Mask(_))
        ));
        assert_eq!(
            normalize(vec![editor("a", ALL, ""); MAX_EDITORS + 1]),
            Err(EditorError::TooMany)
        );
    }
}
