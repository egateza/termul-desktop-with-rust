# ADR 0009: Gambar latar terminal

- Status: Diterima
- Tanggal: 2026-12-08

## Konteks

Terminal bisa diberi gambar latar dari file pilihan user atau dari wallpaper desktop, seperti versi Java. Gambarnya ada
di disk, sedangkan CSP hanya mengizinkan gambar dari aplikasi sendiri (`img-src 'self'`), dan webview tidak boleh bisa
membaca file sembarangan.

## Keputusan

1. **Rust membaca file gambarnya dan mengirim isinya; UI menampilkannya lewat URL `blob:`.** CSP hanya ditambah
   `img-src blob:`. Asset protocol Tauri tidak dinyalakan, karena itu membuka akses baca file lewat URL.
2. **Lokasi gambar selalu dibaca Rust dari config, bukan dari argumen IPC.** Command `terminal_image` tidak menerima path.
   Path dipilih lewat dialog "Buka file" OS, lalu disimpan di config seperti pengaturan lain.
3. **Isi file hanya dikembalikan kalau memang gambar.** Rust memeriksa byte awal file (PNG, JPEG, WebP, GIF, BMP) sebelum
   membaca sisanya, dan ukurannya paling besar 32 MB. SVG tidak diterima karena bisa berisi script. Webview yang disusupi
   pun paling jauh hanya bisa membaca file gambar, bukan key atau file lain.
4. **Wallpaper desktop dicari seperti versi Java:** path dari `SystemParametersInfo`, atau salinan `TranscodedWallpaper`
   milik Windows kalau path itu tidak ada.

## Konsekuensi

- (+) Tidak ada izin baca file umum untuk webview, dan CSP tetap tanpa konten remote.
- (−) Gambar dimuat ulang lewat IPC setiap kali pengaturannya berubah. Ukurannya dibatasi, jadi masih wajar.
- (−) Selama ada gambar latar, terminal memakai renderer DOM, karena renderer WebGL menebalkan huruf di atas latar
  transparan.
