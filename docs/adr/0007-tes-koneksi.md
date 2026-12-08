# ADR 0007: Tes koneksi

- Status: Diterima
- Tanggal: 2026-12-08

## Keputusan

1. **Tes berhenti di login.** Tidak ada shell atau perintah yang dijalankan, dan koneksi (termasuk jump host) ditutup sebelum
   hasilnya ditampilkan, baik berhasil maupun gagal. Host yang dites tidak masuk "Terakhir dipakai".
2. **Host baru tidak dipercaya dan tidak dicatat.** Tes berhenti sebelum login, jadi tidak ada password yang dikirim ke
   server yang belum diverifikasi. Fingerprint-nya baru dikonfirmasi saat menyambung biasa.
3. **Password hanya dari vault, satu kali coba.** Yang tidak tersimpan tidak ditanyakan, dan yang ditolak tidak diulang, supaya
   tes tidak mengunci akun. Kalau vault terkunci, user diminta membukanya.
4. **Paling banyak satu tes berjalan**, dan tes dibatalkan saat user memilih host lain atau menutup pengelola.

## Konsekuensi

- (+) Webview hanya mengirim id host. Alamat dan password-nya diambil Rust.
- (−) Login tanpa password tersimpan tidak bisa dites penuh.
- (−) Server tetap mencatat login dari tes di log-nya sendiri.
