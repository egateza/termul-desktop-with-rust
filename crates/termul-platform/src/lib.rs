//! Kode khusus OS: DWM, Snap Layouts, DPAPI, dan dialog secret native. Diisi mulai Fase 0.
//!
//! Hanya crate ini yang boleh memakai `unsafe`, dengan komentar `// SAFETY:` di setiap blok. Setiap fungsi punya
//! fallback aman di OS yang belum didukung. Crate ini tidak bergantung pada crate TermUL lain.
