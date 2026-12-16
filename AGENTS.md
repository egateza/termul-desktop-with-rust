# Aturan untuk AI agent

TermUL adalah SSH client desktop pribadi. Repo ini menulis ulang versi Java/Swing dengan Rust + Tauri 2. Aplikasi ini
memegang akses dan password ke server produksi, jadi **keamanan credential adalah requirement utama**.

Baca [docs/PLAN.md](docs/PLAN.md) sebelum mulai: fase, cakupan MVP, stack, struktur, dan keputusan terbuka ada di sana.

## Cara kerja

- Komunikasi, dokumen, dan pesan commit memakai Bahasa Indonesia; istilah teknis tetap Bahasa Inggris.
- Kerjakan fase yang sedang berjalan. Fase 1 tidak dimulai sebelum syarat lanjut Fase 0 lolos. Ide fitur baru masuk
  Backlog, kecuali user memintanya dikerjakan sekarang.
- Centang task di `docs/PLAN.md` hanya setelah benar-benar diuji. Yang perlu dilihat di layar (blur, kedip, Snap, pindah
  DPI) dan uji ke server sungguhan ditandai selesai setelah user mengonfirmasi.
- Setiap selesai mengerjakan task dari plan, perbarui juga status dan catatannya di `docs/PLAN.md` pada pekerjaan yang sama.
- Perubahan yang bukan bagian dari plan tidak dicatat di `docs/PLAN.md`, tetapi di `docs/CHANGELOG.md` (tanggal, apa yang
  berubah, alasannya). Buat file itu kalau belum ada.
- Keputusan arsitektur atau keamanan dicatat di `docs/adr/`.
- Commit hanya kalau user meminta. Satu task satu commit, format `feat(ssh): ...`, `fix(vault): ...`.
- Satu pekerjaan satu branch, dibuat dari `main` terbaru sebelum mulai, dengan nama `<bagian>/<pekerjaan>`, misalnya
  `ftp/edit-file`, `desktop/quick-connect`, atau `fix/ftp-mlst`. Jangan menumpuk pekerjaan lain di branch yang sama.
- Branch masuk ke `main` lewat PR setelah CI lolos, lalu dihapus. Jangan push langsung ke `main`. Push dan PR hanya
  kalau user meminta. Rilis tetap hanya dari `main`.

## Versi Java sebagai acuan

Lokasi: `D:\IdeaProjects\my-personal-terminal`. Repo itu **hanya dibaca**, kecuali user meminta perubahan di sana.

- Sebelum menulis sebuah modul, baca kode, test, dan ADR padanannya. Test Java adalah spesifikasi perilaku.
- Tiru perilakunya, bukan struktur kodenya.
- `docs/SECURITY.md` di repo itu tetap berlaku sampai repo ini punya versinya sendiri.

## Aturan keamanan (jangan dilanggar)

1. Secret disimpan dalam tipe yang di-zero saat di-drop (`zeroize`). Jangan simpan sebagai `String` biasa, dan jangan
   beri `Debug`, `Display`, atau `Serialize` yang menampilkan isinya.
2. Secret tersimpan **tidak pernah melewati webview atau IPC Tauri**. Input secret memakai dialog native, dan inject
   dilakukan dari Rust langsung ke channel SSH. Pengecualian yang diketahui: password yang diketik user di terminal.
3. Secret tidak pernah masuk log, pesan error, profil, config, export, atau argumen command. Isi terminal tidak di-log.
4. Host key selalu diverifikasi. Host baru memakai TOFU dengan fingerprint SHA256; key berubah = tolak. Tidak boleh ada
   mode "terima semua", termasuk di kode dev dan test.
5. Auto-sudo hanya boleh ada dengan semua guard di `SECURITY.md` dan test spoofing.
6. Upload remote edit wajib atomic, memeriksa konflik sebelum menimpa, dan mempertahankan mode file.
7. Update aplikasi hanya dipasang kalau tanda tangannya valid, dan tidak boleh downgrade.
8. Output server tidak tepercaya. CSP ketat, tanpa konten remote, izin Tauri minimal, tulis clipboard lewat OSC 52 mati.

## Data user

- Folder data versi Java (`%APPDATA%\TermUL`, `%LOCALAPPDATA%\TermUL`) tidak boleh ditulis. Impor selalu ke salinan.
- Jangan membuka vault atau profil asli user untuk test. Pakai fixture dengan secret palsu.
- Jangan connect ke server user tanpa diminta. Integration test memakai container OpenSSH.
- Nama server, IP, username, dan secret asli tidak boleh masuk repo.

## Aturan kode

**Rust**
- Hanya `apps/desktop` yang boleh bergantung pada Tauri. Arah dependensi mengikuti `docs/PLAN.md`.
- `unsafe` hanya di `termul-platform`, dengan komentar `// SAFETY:` di setiap blok.
- Kode khusus OS ada di `termul-platform`, dengan fallback aman di OS lain.
- Jangan pakai `unwrap()`/`expect()` untuk kegagalan yang bisa terjadi saat aplikasi berjalan. Crate inti memakai tipe
  error yang jelas; pesan untuk user berbahasa Indonesia.
- Jangan blocking di task async; pakai `spawn_blocking` untuk kerja berat seperti Argon2. Jangan menahan lock saat
  `.await` ke jaringan.
- Antrean dan buffer harus punya batas. Output terminal memakai backpressure.
- Setiap task, channel, dan koneksi punya pemilik yang jelas dan berhenti saat tab ditutup.

**TypeScript**
- Mode `strict`, tanpa `any`.
- UI hanya menampilkan dan meneruskan aksi. SSH, file, dan keputusan keamanan ada di Rust.
- Output server tidak pernah dirender sebagai HTML.
- Teks UI ditulis di `src/i18n` (`id.ts` acuannya), tidak langsung di komponen. Lihat ADR 0006.

**Pakai ulang**
- Gaya, komponen, atau logika yang dipakai di lebih dari satu tempat dibuat sekali lalu dipakai ulang, bukan disalin.
  Sebelum menulis yang baru, cari dulu yang sudah ada.
- CSS: nilai yang berulang menjadi variabel (`--hover`, `--active`, `--control-radius`, dan sejenisnya). Perilaku yang
  sama untuk satu jenis elemen ditulis sebagai satu aturan umum. Contohnya hover dan tekan semua `<button>`: elemen yang
  berbeda cukup mengganti variabelnya (`--button-hover`), tanpa menulis aturan `:hover` sendiri.
- React: elemen UI yang muncul di beberapa tempat dibuat menjadi komponen (seperti `PathBar`, `Menu`, `Icon`), dan
  logika yang sama menjadi hook atau fungsi (seperti `useTypeAhead`).
- Rust: logika yang sama di beberapa crate atau command dipindah ke fungsi bersama di crate yang sesuai arah
  dependensinya.
- Kalau menemukan duplikasi di kode yang sedang diubah, satukan sekalian dan catat di `docs/CHANGELOG.md`.

**Dependensi**
- Cek lisensi dan aktivitas rilis sebelum menambah. GPL/AGPL tidak dipakai tanpa persetujuan user.
- `Cargo.lock` dan lockfile npm ikut di-commit.

## Test dan pemeriksaan

- Fitur baru disertai unit test; fitur SSH/SFTP juga disertai integration test. Perbaikan bug disertai test yang gagal
  tanpa perbaikan itu, kalau bisa diuji otomatis.
- Setelah workspace dibuat (M1), semua ini harus lolos sebelum task dianggap selesai:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
npm run build   # di apps/desktop
npm test        # di apps/desktop
```

- Laporkan apa adanya kalau ada yang gagal atau tidak dijalankan. Jangan mematikan test atau lint supaya lolos.
