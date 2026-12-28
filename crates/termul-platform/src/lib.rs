//! Kode khusus OS: DWM, Snap Layouts, DPAPI, daftar font, wallpaper desktop, browser, editor, dialog native, bunyi
//! sistem, dan clipboard.
//!
//! Hanya crate ini yang boleh memakai `unsafe`, dengan komentar `// SAFETY:` di setiap blok. Setiap fungsi punya
//! fallback aman di OS yang belum didukung. Crate ini tidak bergantung pada crate TermUL lain.

pub mod associated;
pub mod blur;
pub mod browser;
pub mod clipboard;
pub mod dialog;
pub mod dpapi;
pub mod environment;
#[cfg(windows)]
mod eye;
pub mod file_icon;
pub mod folder;
pub mod fonts;
pub mod instance;
pub mod local_files;
pub mod open_copy;
pub mod open_file;
pub mod open_with;
pub mod private_dir;
pub mod pty;
pub mod snap;
pub mod sound;
pub mod wallpaper;
pub mod wsl;
