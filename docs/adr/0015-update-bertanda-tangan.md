# ADR 0015: Memasang update bertanda tangan dari aplikasi

- Status: Diterima
- Tanggal: 2026-12-09
- Melanjutkan [ADR 0010](0010-periksa-update.md), yang hanya memberi tahu.

## Konteks

User ingin update bisa dipasang dari dalam aplikasi, tanpa mengunduh dan menjalankan installer sendiri. Aturan keamanan 7
mewajibkan update hanya dipasang kalau tanda tangannya valid, dan tidak boleh downgrade. Installer Windows kita belum
bertanda tangan Authenticode.

## Keputusan

1. **`tauri-plugin-updater` 2.x, hanya dari Rust.** Lisensi Apache-2.0 OR MIT, bagian dari repo resmi Tauri. Webview
   tidak diberi izin plugin ini. UI memanggil command `update_install` dengan nomor versi saja, yang diperiksa sebagai
   semver. TLS dan proxy memakai milik OS (`native-tls`, `system-proxy`), sama dengan ureq di ADR 0010.
2. **Tanda tangan minisign dengan kunci TermUL sendiri.** Kunci publik ada di `tauri.conf.json`. Kunci privat dan
   password-nya disimpan pembuat rilis di luar repo (bawaan `~/.tauri/termul-rust.key`), dan tidak pernah lewat
   argumen command atau CI.
3. **Tanda tangan mengikat nomor versi (`requireSignedVersion`).** `latest.json` sendiri tidak bertanda tangan. Tanpa
   pengikatan ini, `latest.json` yang dipalsukan bisa memasangkan nomor versi baru dengan installer lama yang tanda
   tangannya sah, sehingga terjadi downgrade. `release.ps1` menandatangani dengan `--app-version` dan memeriksa hasilnya.
   Versi yang tidak lebih baru selalu ditolak (`allowDowngrades` tetap mati).
4. **Setiap rilis punya `latest.json` sendiri.** Aplikasi memilih versi lewat daftar rilis (ADR 0010), lalu membaca
   `releases/download/v<versi>/latest.json`. Alasannya, rilis uji tidak pernah menjadi "latest" di GitHub.
5. **Alamat installer harus aset rilis versi yang sama di repo ini.** Tanda tangan yang menentukan keaslian. Pembatasan
   alamat ini menjaga ukuran unduhan, karena plugin tidak membatasi ukuran unduhan. Unduhan juga dibatasi 10 menit.
6. **Installer berjalan dalam mode passive** (`/P /UPDATE /R`). Hanya ada bilah progres tanpa pertanyaan, lalu TermUL
   dibuka lagi. Instalasi per user, jadi tidak ada UAC. Salinan edit dibersihkan dulu (`on_before_exit`), karena proses
   ditutup tanpa `RunEvent::Exit`.
7. **Tidak ada yang dipasang sendiri.** Pemeriksaan tetap otomatis seperti ADR 0010, tetapi unduh dan pasang hanya
   terjadi setelah user menekan Perbarui. Dialog menyebut tab dan file edit yang akan ikut tertutup.
8. **Build uji (`--features uji-update`)** boleh mengganti lokasi rilis dan kunci publik lewat env, supaya alurnya bisa
   dicoba dengan server lokal. Tanda tangan tetap diperiksa. Fitur ini tidak dipakai `release.ps1`.

## Konsekuensi

- (+) Update cukup satu klik, dan installer yang diubah, ditandatangani kunci lain, atau versi lama yang diberi label
  baru ditolak sebelum dijalankan. Ketiganya sudah dicoba dengan server lokal.
- (−) Kehilangan kunci privat atau password-nya berarti pemakai harus memasang versi berikutnya secara manual, dengan
  kunci baru di dalamnya. Kunci yang bocor harus diganti dengan cara yang sama.
- (−) Rilis yang terbit sebelum fitur ini tidak punya `latest.json`, jadi tidak bisa dipasang dari aplikasi. Pesannya
  mengarahkan ke halaman rilis.
- (−) Installer masih tanpa Authenticode, jadi SmartScreen tetap bisa memperingatkan saat pemasangan manual.
