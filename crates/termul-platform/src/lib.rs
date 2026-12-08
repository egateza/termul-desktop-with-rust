//! Kode khusus OS: DWM, Snap Layouts, DPAPI, daftar font, wallpaper desktop, browser, dan dialog native.
//!
//! Hanya crate ini yang boleh memakai `unsafe`, dengan komentar `// SAFETY:` di setiap blok. Setiap fungsi punya
//! fallback aman di OS yang belum didukung. Crate ini tidak bergantung pada crate TermUL lain.

pub mod blur;
pub mod browser;
pub mod dialog;
pub mod dpapi;
pub mod folder;
pub mod fonts;
pub mod instance;
pub mod open_file;
pub mod snap;
pub mod wallpaper;
