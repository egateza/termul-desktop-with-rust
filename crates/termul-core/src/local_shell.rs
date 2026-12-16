//! Shell untuk terminal lokal, seperti `LocalShells` versi Java (ADR 0005 di repo Java): daftar shell yang terpasang,
//! tanpa profil buatan user. Logikanya murni (OS, environment, dan pemeriksa file disuntikkan), supaya bisa diuji di OS
//! mana pun.

use std::path::{Path, PathBuf};

use crate::paths::Os;

/// Shell di Linux dan macOS kalau `$SHELL` dan `/etc/shells` tidak menghasilkan apa pun.
const MAC_FALLBACK: &str = "/bin/zsh";
const LINUX_FALLBACK: &str = "/bin/bash";

/// Satu shell yang bisa dibuka sebagai tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shell {
    /// Tetap sama antar deteksi; UI memilih shell lewat key ini, bukan lewat perintahnya.
    pub key: String,
    pub name: String,
    /// Program beserta argumennya.
    pub command: Vec<String>,
}

impl Shell {
    fn new(key: impl Into<String>, name: impl Into<String>, command: Vec<String>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            command,
        }
    }

    /// Nama file programnya tanpa folder, untuk keterangan di UI.
    pub fn program(&self) -> &str {
        self.command
            .first()
            .map_or("", |program| base_name(program))
    }

    /// Perintah yang dijalankan. Distro WSL mulai di home Linux (`--cd ~`), bukan di home Windows yang terbuka sebagai
    /// `/mnt/c/Users/...`.
    pub fn start_command(&self) -> Vec<String> {
        let mut command = self.command.clone();
        if self.key.starts_with(WSL_PREFIX) && !command.iter().any(|arg| arg == "--cd") {
            command.splice(1..1, ["--cd".to_owned(), "~".to_owned()]);
        }
        command
    }
}

const WSL_PREFIX: &str = "wsl:";

/// Shell yang terpasang di mesin ini, ditambah distro WSL. Yang pertama adalah pilihan utama. Blocking: membaca
/// `/etc/shells` dan memeriksa file.
pub fn detect_current(wsl_distros: &[String]) -> Vec<Shell> {
    let os = Os::current();
    let etc_shells = match os {
        Os::Windows => String::new(),
        Os::Mac | Os::Other => std::fs::read_to_string("/etc/shells").unwrap_or_default(),
    };
    let env = |name: &str| std::env::var(name).ok();
    detect(
        os,
        &env,
        &|path: &Path| path.is_file(),
        &etc_shells,
        wsl_distros,
    )
}

/// Variabel yang ditambahkan ke environment shell, di atas yang diwarisi dari TermUL (`inherited`).
pub fn extra_environment(inherited: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    extra_for(Os::current(), inherited)
}

/// Variabel yang diteruskan ke distro WSL lewat `WSLENV`; WSL tidak membawa variabel Windows lainnya.
const FOR_WSL: [&str; 2] = ["COLORTERM", "TERM_PROGRAM"];

fn extra_for(os: Os, inherited: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let mut env = vec![
        ("TERM".to_owned(), "xterm-256color".to_owned()),
        ("COLORTERM".to_owned(), "truecolor".to_owned()),
        ("TERM_PROGRAM".to_owned(), "TermUL".to_owned()),
    ];
    let filled = |name: &str| inherited(name).is_some_and(|value| !value.trim().is_empty());
    match os {
        Os::Windows => {
            let existing = inherited("WSLENV").unwrap_or_default();
            let mut names: Vec<&str> = existing
                .split(':')
                .filter(|name| !name.is_empty())
                .collect();
            for name in FOR_WSL {
                // Nama di WSLENV boleh diberi flag, misalnya `PATH/l`.
                if !names
                    .iter()
                    .any(|known| known.split('/').next() == Some(name))
                {
                    names.push(name);
                }
            }
            env.push(("WSLENV".to_owned(), names.join(":")));
        }
        // Aplikasi yang dibuka dari Finder tidak mendapat locale, sehingga zsh salah menampilkan huruf non-ASCII.
        Os::Mac | Os::Other => {
            if !["LANG", "LC_ALL", "LC_CTYPE"]
                .iter()
                .any(|name| filled(name))
            {
                env.push(("LANG".to_owned(), "en_US.UTF-8".to_owned()));
            }
        }
    }
    env
}

/// `env` membaca variabel tanpa peduli huruf besar-kecil di Windows, seperti `std::env::var`.
pub(crate) fn detect(
    os: Os,
    env: &dyn Fn(&str) -> Option<String>,
    executable: &dyn Fn(&Path) -> bool,
    etc_shells: &str,
    wsl_distros: &[String],
) -> Vec<Shell> {
    match os {
        Os::Windows => detect_windows(env, executable, wsl_distros),
        Os::Mac | Os::Other => detect_unix(os, env, executable, etc_shells),
    }
}

/// Shell login (`-l`), supaya PATH dari profil shell terbaca. Urutan: `$SHELL`, lalu isi `/etc/shells`, satu per nama.
fn detect_unix(
    os: Os,
    env: &dyn Fn(&str) -> Option<String>,
    executable: &dyn Fn(&Path) -> bool,
    etc_shells: &str,
) -> Vec<Shell> {
    let login = env("SHELL").into_iter();
    let listed = etc_shells.lines().map(|line| line.trim().to_owned());
    let mut result: Vec<Shell> = Vec::new();
    for path in login.chain(listed) {
        if !path.starts_with('/') || !executable(Path::new(&path)) {
            continue;
        }
        let name = base_name(&path).to_owned();
        if result.iter().all(|shell| shell.name != name) {
            result.push(Shell::new(&path, name, vec![path.clone(), "-l".to_owned()]));
        }
    }
    if result.is_empty() {
        let fallback = if matches!(os, Os::Mac) {
            MAC_FALLBACK
        } else {
            LINUX_FALLBACK
        };
        result.push(Shell::new(
            fallback,
            base_name(fallback),
            vec![fallback.to_owned(), "-l".to_owned()],
        ));
    }
    result
}

/// PowerShell 7, Windows PowerShell, cmd, Git Bash, lalu distro WSL. PowerShell 7 menjadi pilihan utama kalau ada.
fn detect_windows(
    env: &dyn Fn(&str) -> Option<String>,
    executable: &dyn Fn(&Path) -> bool,
    wsl_distros: &[String],
) -> Vec<Shell> {
    let root = env("SystemRoot").unwrap_or_else(|| r"C:\Windows".to_owned());
    let program_files = env("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".to_owned());
    let system32 = Path::new(&root).join("System32");
    let path = env("PATH");
    let mut result = Vec::new();

    let pwsh = find_in_path("pwsh.exe", path.as_deref(), executable).or_else(|| {
        let installed = Path::new(&program_files).join(r"PowerShell\7\pwsh.exe");
        executable(&installed).then_some(installed)
    });
    if let Some(pwsh) = pwsh {
        result.push(Shell::new(
            "pwsh",
            "PowerShell 7",
            vec![text(&pwsh), "-NoLogo".to_owned()],
        ));
    }

    let builtin = system32.join(r"WindowsPowerShell\v1.0\powershell.exe");
    let powershell = if executable(&builtin) {
        text(&builtin)
    } else {
        "powershell.exe".to_owned()
    };
    result.push(Shell::new(
        "powershell",
        "Windows PowerShell",
        vec![powershell, "-NoLogo".to_owned()],
    ));

    let cmd = env("ComSpec").map_or_else(|| system32.join("cmd.exe"), PathBuf::from);
    let cmd = if executable(&cmd) {
        text(&cmd)
    } else {
        "cmd.exe".to_owned()
    };
    result.push(Shell::new("cmd", "Command Prompt", vec![cmd]));

    if let Some(bash) = git_bash(env, executable, &program_files, path.as_deref()) {
        result.push(Shell::new(
            "git-bash",
            "Git Bash",
            vec![text(&bash), "--login".to_owned(), "-i".to_owned()],
        ));
    }

    let wsl = text(&system32.join("wsl.exe"));
    for distro in wsl_distros {
        result.push(Shell::new(
            format!("{WSL_PREFIX}{distro}"),
            format!("WSL · {distro}"),
            vec![wsl.clone(), "-d".to_owned(), distro.clone()],
        ));
    }
    result
}

/// `bin\bash.exe` milik Git for Windows, bukan `git-bash.exe` yang membuka window mintty sendiri: dari lokasi instalasi
/// umum, atau dari `git.exe` di PATH (`<Git>\cmd\git.exe`).
fn git_bash(
    env: &dyn Fn(&str) -> Option<String>,
    executable: &dyn Fn(&Path) -> bool,
    program_files: &str,
    path: Option<&str>,
) -> Option<PathBuf> {
    let mut candidates = vec![Path::new(program_files).join(r"Git\bin\bash.exe")];
    if let Some(x86) = env("ProgramFiles(x86)") {
        candidates.push(Path::new(&x86).join(r"Git\bin\bash.exe"));
    }
    if let Some(local) = env("LOCALAPPDATA") {
        candidates.push(Path::new(&local).join(r"Programs\Git\bin\bash.exe"));
    }
    if let Some(git) = find_in_path("git.exe", path, executable)
        && let Some(root) = git.parent().and_then(Path::parent)
    {
        candidates.push(root.join(r"bin\bash.exe"));
    }
    candidates
        .into_iter()
        .find(|candidate| executable(candidate))
}

/// Mencari `exe` di PATH Windows: dipisah `;`, dan entrinya boleh berkutip.
fn find_in_path(
    exe: &str,
    path: Option<&str>,
    executable: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    path?
        .split(';')
        .map(|dir| dir.trim().replace('"', ""))
        .filter(|dir| !dir.is_empty())
        .map(|dir| Path::new(&dir).join(exe))
        .find(|candidate| executable(candidate))
}

/// Nama distro dari output `wsl.exe --list --quiet`. Output-nya UTF-16LE, atau UTF-8 kalau `WSL_UTF8=1`. Baris yang bukan
/// nama distro yang wajar dilewati, begitu juga distro milik Docker Desktop yang dikelola Docker sendiri.
pub fn wsl_distro_names(output: &[u8]) -> Vec<String> {
    let utf16 = output.len() >= 2
        && output.len().is_multiple_of(2)
        && output.iter().skip(1).step_by(2).all(|&b| b == 0);
    let decoded = if utf16 {
        let units: Vec<u16> = output
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(output).into_owned()
    };
    decoded
        .lines()
        .map(|line| line.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}' || c == '\0'))
        .filter(|name| {
            is_distro_name(name) && !name.to_ascii_lowercase().starts_with("docker-desktop")
        })
        .map(str::to_owned)
        .collect()
}

/// Nama yang aman diteruskan sebagai argumen `wsl.exe`. Nama dari WSL sendiri selalu cocok.
fn is_distro_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && name.len() <= 64
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(name, value)| (name.to_ascii_uppercase(), (*value).to_owned()))
            .collect();
        move |name| map.get(&name.to_ascii_uppercase()).cloned()
    }

    fn existing(paths: &[&str]) -> impl Fn(&Path) -> bool {
        let set: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        move |path| set.iter().any(|known| known == path)
    }

    fn keys(shells: &[Shell]) -> Vec<&str> {
        shells.iter().map(|shell| shell.key.as_str()).collect()
    }

    #[test]
    fn windows_mendeteksi_powershell_cmd_git_bash_dan_wsl() {
        let env = env(&[
            ("Path", r"C:\Program Files\Git\cmd"),
            ("SystemRoot", r"C:\Windows"),
            ("ProgramFiles", r"C:\Program Files"),
            ("ComSpec", r"C:\Windows\system32\cmd.exe"),
        ]);
        let pwsh = text(&Path::new(r"C:\Program Files").join(r"PowerShell\7\pwsh.exe"));
        let bash = text(&Path::new(r"C:\Program Files").join(r"Git\bin\bash.exe"));
        let cmd = r"C:\Windows\system32\cmd.exe";
        let shells = detect(
            Os::Windows,
            &env,
            &existing(&[&pwsh, &bash, cmd]),
            "",
            &["Ubuntu".to_owned()],
        );

        assert_eq!(
            keys(&shells),
            ["pwsh", "powershell", "cmd", "git-bash", "wsl:Ubuntu"]
        );
        assert_eq!(shells[0].command, [pwsh.as_str(), "-NoLogo"]);
        assert_eq!(shells[1].command, ["powershell.exe", "-NoLogo"]);
        assert_eq!(shells[2].command, [cmd]);
        assert_eq!(shells[3].command, [bash.as_str(), "--login", "-i"]);
        let wsl = text(&Path::new(r"C:\Windows").join("System32").join("wsl.exe"));
        assert_eq!(shells[4].command, [wsl.as_str(), "-d", "Ubuntu"]);
        assert_eq!(shells[4].name, "WSL · Ubuntu");

        let bare = detect(Os::Windows, &env_none, &existing(&[]), "", &[]);
        assert_eq!(keys(&bare), ["powershell", "cmd"]);
    }

    fn env_none(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn pwsh_dari_path_lalu_powershell_bawaan() {
        let env = env(&[
            (
                "Path",
                r#"C:\Windows\System32;"C:\Program Files\PowerShell\7""#,
            ),
            ("SystemRoot", r"C:\Windows"),
        ]);
        let pwsh = text(&Path::new(r"C:\Program Files\PowerShell\7").join("pwsh.exe"));
        let shells = detect(Os::Windows, &env, &existing(&[&pwsh]), "", &[]);
        assert_eq!(shells[0].command, [pwsh.as_str(), "-NoLogo"]);

        let builtin = text(
            &Path::new(r"C:\Windows")
                .join("System32")
                .join(r"WindowsPowerShell\v1.0\powershell.exe"),
        );
        let shells = detect(Os::Windows, &env, &existing(&[&builtin]), "", &[]);
        assert_eq!(shells[0].command, [builtin.as_str(), "-NoLogo"]);
    }

    // `\` hanya pemisah folder di Windows, jadi `Path::parent` dari path Windows hanya benar di sana. Kodenya sendiri hanya
    // dipakai di Windows.
    #[cfg(windows)]
    #[test]
    fn git_bash_dari_git_di_path() {
        let env = env(&[
            ("Path", r"D:\Tools\Git\cmd"),
            ("ProgramFiles", r"C:\Program Files"),
        ]);
        let git = text(&Path::new(r"D:\Tools\Git\cmd").join("git.exe"));
        let bash = text(&Path::new(r"D:\Tools\Git").join(r"bin\bash.exe"));
        let shells = detect(Os::Windows, &env, &existing(&[&git, &bash]), "", &[]);
        assert_eq!(
            shells.last().map(|shell| shell.command.clone()),
            Some(vec![bash, "--login".to_owned(), "-i".to_owned()])
        );
    }

    #[test]
    fn unix_dari_shell_login_dan_etc_shells_satu_per_nama() {
        let etc = "# /etc/shells\n/bin/bash\n/bin/zsh\n/usr/bin/bash\n/opt/homebrew/bin/fish\n/bin/gone\n\n";
        let shells = detect(
            Os::Mac,
            &env(&[("SHELL", "/bin/zsh")]),
            &existing(&[
                "/bin/bash",
                "/bin/zsh",
                "/usr/bin/bash",
                "/opt/homebrew/bin/fish",
            ]),
            etc,
            &["Ubuntu".to_owned()],
        );
        let names: Vec<&str> = shells.iter().map(|shell| shell.name.as_str()).collect();
        assert_eq!(names, ["zsh", "bash", "fish"]);
        assert_eq!(shells[0].command, ["/bin/zsh", "-l"]);
        assert_eq!(shells[2].command, ["/opt/homebrew/bin/fish", "-l"]);
    }

    #[test]
    fn unix_tanpa_shell_memakai_cadangan_per_os() {
        let mac = detect(Os::Mac, &env_none, &existing(&[]), "", &[]);
        assert_eq!(mac[0].command, ["/bin/zsh", "-l"]);
        let relative = detect(
            Os::Other,
            &env(&[("SHELL", "zsh")]),
            &existing(&["zsh"]),
            "",
            &[],
        );
        assert_eq!(relative[0].command, ["/bin/bash", "-l"]);
    }

    fn value(env: &[(String, String)], name: &str) -> Option<String> {
        env.iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }

    #[test]
    fn environment_untuk_terminal_dan_utf8() {
        let mac = extra_for(Os::Mac, &env(&[("TERM", "dumb")]));
        assert_eq!(value(&mac, "TERM").as_deref(), Some("xterm-256color"));
        assert_eq!(value(&mac, "COLORTERM").as_deref(), Some("truecolor"));
        assert_eq!(value(&mac, "TERM_PROGRAM").as_deref(), Some("TermUL"));
        assert_eq!(value(&mac, "LANG").as_deref(), Some("en_US.UTF-8"));

        assert_eq!(
            value(
                &extra_for(Os::Mac, &env(&[("LANG", "id_ID.UTF-8")])),
                "LANG"
            ),
            None
        );
        assert_eq!(
            value(
                &extra_for(Os::Other, &env(&[("LC_ALL", "C.UTF-8")])),
                "LANG"
            ),
            None
        );
        assert_eq!(value(&extra_for(Os::Windows, &env_none), "LANG"), None);
    }

    #[test]
    fn variabel_terminal_diteruskan_ke_wsl() {
        let fresh = extra_for(Os::Windows, &env_none);
        assert_eq!(
            value(&fresh, "WSLENV").as_deref(),
            Some("COLORTERM:TERM_PROGRAM")
        );
        let existing = extra_for(
            Os::Windows,
            &env(&[("WSLENV", "USERPROFILE/p:COLORTERM/u:")]),
        );
        assert_eq!(
            value(&existing, "WSLENV").as_deref(),
            Some("USERPROFILE/p:COLORTERM/u:TERM_PROGRAM")
        );
        assert_eq!(value(&extra_for(Os::Mac, &env_none), "WSLENV"), None);
    }

    #[test]
    fn wsl_mulai_di_home_linux() {
        let shell = Shell::new(
            "wsl:Ubuntu",
            "WSL · Ubuntu",
            vec!["wsl.exe".into(), "-d".into(), "Ubuntu".into()],
        );
        assert_eq!(
            shell.start_command(),
            ["wsl.exe", "--cd", "~", "-d", "Ubuntu"]
        );
        let cmd = Shell::new("cmd", "Command Prompt", vec!["cmd.exe".into()]);
        assert_eq!(cmd.start_command(), ["cmd.exe"]);
        assert_eq!(cmd.program(), "cmd.exe");
    }

    #[test]
    fn nama_distro_dari_output_utf16_dan_utf8() {
        let utf16: Vec<u8> = "Ubuntu\r\ndocker-desktop\r\nDebian-12\r\n\r\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(wsl_distro_names(&utf16), ["Ubuntu", "Debian-12"]);
        assert_eq!(
            wsl_distro_names(b"\xef\xbb\xbfUbuntu\nkali-linux\n"),
            ["Ubuntu", "kali-linux"]
        );
    }

    #[test]
    fn baris_yang_bukan_nama_distro_dilewati() {
        let output = "Ubuntu; calc\n-d\nWindows Subsystem for Linux has no installed distributions.\nok.name_1\n";
        assert_eq!(wsl_distro_names(output.as_bytes()), ["ok.name_1"]);
    }
}
