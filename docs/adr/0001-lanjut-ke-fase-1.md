# ADR 0001: Lanjut ke Fase 1 sebelum semua syarat Fase 0 dikonfirmasi

- Status: Diterima, dengan syarat yang masih terbuka
- Tanggal: 2026-12-07

## Konteks

Plan meminta G1–G5 lolos sebelum Fase 1 dimulai. Keadaannya saat keputusan ini dibuat:

| # | Syarat | Keadaan |
|---|---|---|
| G1 | Window lebih mulus daripada versi Java | **Belum dikonfirmasi user** |
| G2 | Responsif dan Ctrl+C bekerja saat output deras | Lolos di pengujian otomatis |
| G3 | RAM tidak lebih besar daripada versi Java | Lolos untuk prototipe: 118–123 MB dibanding 188 MB dengan 5 tab SSH |
| G4 | Skenario SSH dan vault berhasil | Lolos dengan container dan vault palsu; **server staging dan salinan vault asli belum dicoba** |
| G5 | User nyaman dengan kode Rust | **Belum terpenuhi, risikonya diterima user**: belum pernah belajar Rust, dan proyek ini sekaligus menjadi sarana belajar |

## Keputusan

User meminta Fase 1 dimulai setelah melihat status di atas. G1 dan G4 tetap terbuka dan tidak dianggap lolos.
G5 tidak lagi menghalangi.

## Konsekuensi

- (+) Profil host membuat uji ke server staging lebih mudah, karena servernya bisa diimpor dari versi Java.
- (−) Kalau G1 ternyata gagal, pekerjaan Fase 1 di UI ikut terbuang. Crate inti tidak bergantung pada Tauri, jadi masih
  bisa dipakai.
- (−) Untuk sementara user belum bisa meninjau sendiri kode Rust yang memegang credential. Karena itu test untuk host key,
  secret, dan vault tidak boleh dikurangi.
- G4 untuk vault harus dikonfirmasi sebelum impor vault di M4 dianggap selesai. Dikonfirmasi user pada 2026-12-08:
  password dari vault asli terbaca.
