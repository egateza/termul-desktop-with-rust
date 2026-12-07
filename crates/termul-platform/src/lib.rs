//! Kode khusus OS: DWM, Snap Layouts, DPAPI, dan dialog secret native.
//!
//! Hanya crate ini yang boleh memakai `unsafe`, dengan komentar `// SAFETY:` di setiap blok. Setiap fungsi punya
//! fallback aman di OS yang belum didukung. Crate ini tidak bergantung pada crate TermUL lain.

pub mod blur;
pub mod dialog;
pub mod dpapi;
pub mod snap;
