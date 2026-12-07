# Plan: TermUL versi Rust

- Status: Fase 0 berjalan. Kodenya selesai; menunggu penilaian user di layar, server staging, dan salinan vault
- Tanggal: 2026-12-07
- Versi Java (acuan perilaku): `D:\IdeaProjects\my-personal-terminal`

Legenda: `[ ]` belum, `[~]` sedang, `[x]` selesai.

## Tujuan

Mengganti TermUL Java/Swing dengan versi Rust, terutama supaya integrasi Windows (DWM, transparansi, Snap, DPI) tidak
lagi terhalang AWT/Swing. Target utama Windows, lalu macOS. Linux dan Android menyusul.

Yang **bukan** tujuan:

- Menyamai semua fitur Java sebelum versi Rust dipakai.
- Menghemat RAM dengan segala cara. WebView2 punya biaya sendiri, jadi RAM diukur, bukan diasumsikan turun.

## Prinsip

1. **Uji risiko terbesar dulu.** Rewrite baru diputuskan setelah Fase 0 lolos.
2. **Versi Java tetap dipakai** sampai versi Rust bisa menggantikannya. Selama itu versi Java hanya menerima perbaikan bug.
3. **Data Java tidak pernah ditulis oleh versi Rust.** Versi Rust punya folder sendiri dan mengimpor salinannya.
4. **Aturan keamanan lama tetap berlaku** (`docs/SECURITY.md` di repo Java).
5. **Inti tidak bergantung pada Tauri**, supaya bisa dipakai ulang di Android.

## Ringkasan fase

Perkiraan dalam **hari aktif**: AI menulis sebagian besar kode, kamu mengarahkan, meninjau, dan menguji selama
beberapa jam di hari itu. Dihitung ulang setelah Fase 0.

| Fase | Hasil | Pengerjaan | Masa uji pakai |
|---|---|---|---|
| 0. Prototipe | Keputusan lanjut atau berhenti | 2–3 hari | - |
| **1. MVP** | **SSH harian: host, terminal, vault, inject password** | **3–5 hari** | 5 hari kerja |
| 2. File remote | SFTP dan edit dengan editor lokal | 2–4 hari | Sambil dipakai |
| 3. Pengganti versi Java | Auto-sudo, edit file root, terminal lokal, tunnel, update | 4–7 hari | 2 minggu |
| 4. macOS | Rilis macOS | 2–4 hari | Sambil dipakai |
| 5. Android | Uji kelayakan, lalu plan terpisah | Belum diperkirakan | - |

Dasarnya riwayat git versi Java: Fase 1–4 diperkirakan sekitar 7 minggu, tetapi commit-nya selesai dalam sekitar 1 jam,
dan Fase 5–6 menyusul dalam 9 jam sejak commit pertama. Seluruh riwayatnya tersebar di 19 hari aktif. Versi Rust diberi
kelonggaran karena bahasanya baru bagimu, dan karena masalah window native harus dicoba langsung di layar.

## Stack

| Area | Pilihan |
|---|---|
| Aplikasi | Tauri 2 |
| UI | React + TypeScript + Vite |
| Terminal | `@xterm/xterm` + addon WebGL |
| Async | `tokio` |
| SSH / SFTP | `russh` / `russh-sftp` |
| API Windows | crate `windows` (DWM, DPAPI, window procedure) |
| Vault | `argon2`, `aes-gcm`, `zeroize` |
| Data | `serde` + JSON |
| Terminal lokal (Fase 3) | `portable-pty`, dibungkus trait karena rilis terakhirnya Feb 2025 |
| Lisensi dependensi | `cargo-deny` sejak commit pertama |

## Struktur

```
crates/
├─ termul-core/       profil, config, lokasi data, impor dari versi Java
├─ termul-vault/      format vault.bin, kunci dari OS lewat trait KeyProtector
├─ termul-ssh/        koneksi, auth, known_hosts, jump host
├─ termul-sftp/       operasi file, remote edit (Fase 2)
└─ termul-platform/   kode khusus OS: DWM, Snap, DPAPI, dialog secret
apps/desktop/
├─ src/               UI React
└─ src-tauri/         command, event, wiring
```

Arah dependensi: `desktop → sftp → ssh → core`, `desktop → vault → core`, dan `desktop → platform`. Hanya
`apps/desktop` yang boleh memakai Tauri. `unsafe` hanya boleh ada di `termul-platform`.

## Fase 0: Prototipe

Kode prototipe boleh dibuang. Batas waktunya **5 hari aktif**, tidak diperpanjang.

**Persiapan**
- [x] Pasang Rust (`rustup`, toolchain MSVC) dan Visual Studio Build Tools: Rust 1.100.1, Visual Studio 2022, Node 24
- [~] Catat angka pembanding versi Java: startup, RAM idle, RAM 5 tab, RAM dan CPU saat output deras.
  Diukur dengan `tools/ukur.ps1`; baru RAM saat dipakai yang tercatat. Jangan menjalankan instance kedua untuk mengukur:
  saat start, versi Java menulis ulang menu Explorer di registry walaupun `termul.home` diisi

**A. Window (dikerjakan pertama)**

Kodenya sudah ada; `[~]` di bawah ini menunggu penilaian user di layar.

- [~] Title bar sendiri, resize dari tepi, seret, Snap Layouts saat hover tombol maximize.
  Tombol maximize sudah melapor sebagai `HTMAXBUTTON`; menu Snap-nya sendiri belum dilihat
- [~] Latar terminal tembus dengan teks solid, ditambah blur/acrylic/mica.
  Blur sempat berkedip saat window digeser: `Effect::Blur` dari Tauri memakai `AccentFlags = 2`. Sekarang blur dipasang
  `termul-platform` dengan flag 0 seperti versi Java: 465–490 lompatan per 4 detik menjadi 0, diukur per frame. Acrylic
  dan Mica tidak berkedip, tetapi acrylic tampil abu-abu rata selama window tidak aktif
- [~] Maximize, restore, dan Snap tanpa kedip. Ukuran maximize dan restore sudah tepat
- [~] Pindah monitor 100% ↔ 125%. Ukuran logis dan area tombol tetap tepat; baru diuji dengan memindah window lewat API
- [~] xterm.js menerima output deras dari generator lokal, sambil window di-resize

Hasil ukur prototipe, build release, 2026-12-07 (RAM = working set privat semua proses, termasuk WebView2):

| Keadaan | Rust | Java |
|---|---|---|
| Startup sampai UI siap, dihitung dari `main` | 0,7–1,0 detik | belum diukur |
| RAM 1 tab kosong | 105 MB | belum diukur |
| RAM 5 tab kosong | 111–135 MB | belum diukur |
| RAM saat dipakai, jumlah tab tidak dicatat | - | 128 MB |
| Output deras | 12–14 MB/s, 141–144 fps, frame terlama 14 ms | belum diukur |
| Output deras sambil di-resize | 6–12 MB/s, 83–135 fps, frame terlama 28 ms | belum diukur |
| RAM dan CPU saat output deras | 413 MB, sekitar 3 core | belum diukur |
| RAM 1 tab uji + 1 tab SSH | 112 MB | belum diukur |
| Output deras lewat SSH (container lokal) | 10–11 MB/s, 144 fps, 233 MB, sekitar 2,6 core | belum diukur |

Prototipe belum punya vault dan profil, jadi RAM-nya masih akan naik. Angka RAM saat output deras adalah risiko G3.

**B. SSH dan vault**

Keputusannya dicatat di ADR 0003.

- [~] `russh` ke container OpenSSH dan server staging: key, password, keyboard-interactive, satu jump host.
  Semua skenario lolos di container, termasuk host key berubah, Ctrl+C saat output deras, dan server membeku:
  `cargo test -p termul-ssh --test openssh -- --ignored` (butuh Docker). **Server staging menunggu user**, lewat tombol
  Sambungkan SSH di aplikasi
- [~] Buka **salinan** `vault.bin` dengan master password, dan salinan `vault.bin.dpapi` lewat DPAPI.
  Lolos dengan vault berisi secret palsu yang dibuat kode versi Java. **Salinan vault asli menunggu user**:
  `cargo run --example cek_vault -- <folder salinan>\vault.bin`
- [x] Dialog secret native: password diterima Rust tanpa melewati webview

**Syarat lanjut (semua harus lolos)**

| # | Syarat |
|---|---|
| G1 | Transparansi, blur, Snap, dan pindah DPI terasa lebih mulus daripada versi Java, dinilai berdampingan |
| G2 | UI tetap responsif dan Ctrl+C tetap bekerja selama output deras |
| G3 | Total RAM (proses utama + semua WebView2) tidak lebih besar daripada versi Java di skenario yang sama |
| G4 | Semua skenario SSH dan vault di bagian B berhasil |
| G5 | Kamu nyaman membaca, mengubah, dan men-debug kode Rust-nya |

G1 gagal = berhenti, karena alasan utama pindah hilang. Syarat lain yang gagal = cari penyebabnya dalam sisa waktu,
lalu putuskan. Hasilnya dicatat sebagai ADR 0001.

## Fase 1: MVP

**Sasaran:** satu hari kerja penuh memakai SSH tanpa membuka versi Java, kecuali untuk SFTP dan edit file.

Ini menyelesaikan dua dari tiga masalah awal TermUL: mengingat host, dan password sudo/su. Masalah ketiga, edit file
remote, masuk Fase 2 karena butuh SFTP dan paling berisiko merusak file di server.

### Masuk MVP

| Fitur | Batas di MVP |
|---|---|
| Profil host | Grup, cari, tambah/edit/hapus, warna environment |
| Impor dari versi Java | Profil SSH, `known_hosts`, dan vault; satu arah |
| Koneksi SSH | Key, password, keyboard-interactive, key default di `~/.ssh`, jump host |
| Host key | TOFU dengan fingerprint; key berubah = ditolak |
| Terminal | Multi-tab, resize, copy/paste, cari, scrollback, reconnect |
| Vault | Master password, "Ingat di PC ini", auto-lock |
| Inject password | Hotkey sudo `Ctrl+Shift+P` dan root `Ctrl+Shift+R` |
| Pengaman host sensitif | Bingkai merah dan konfirmasi paste multi-baris |
| Tampilan | Tema gelap dan terang, font, transparansi, blur |
| Distribusi | Installer Windows, dipasang manual |

### Tidak masuk MVP

- Fase 2–3: SFTP, remote edit, auto-sudo, terminal lokal/WSL, tunnel, snippet, split tab, kunci profil sensitif, update otomatis.
- Tidak dijadwalkan: lihat [Backlog](#backlog).

Auto-sudo sengaja ditunda. Hotkey sudah menyelesaikan masalahnya, dan auto-sudo butuh guard anti-spoofing yang lengkap.

### Urutan pengerjaan

Setiap langkah menghasilkan sesuatu yang bisa dijalankan.

**M1. Fondasi**
- [~] Cargo workspace, aplikasi Tauri, CI Windows: `fmt`, `clippy`, test, `cargo-deny`.
  Kerangka workspace dan aplikasi sudah ada (dibuat lebih awal atas permintaan user); CI belum
- [ ] CSP ketat, tanpa konten remote, izin Tauri seminimal mungkin
- [ ] Window dari prototipe dirapikan ke `termul-platform`
- [ ] Log ke file, tanpa secret dan tanpa isi terminal

**M2. Satu terminal SSH**

Sebagian besar sudah dibuat di Fase 0 bagian B, karena prototipenya perlu dicoba ke server staging. Dirapikan setelah
syarat lanjut Fase 0 lolos.

- [~] Koneksi dengan auth key/password dan verifikasi host key sejak awal (tidak ada mode "terima semua", termasuk saat dev)
- [~] Output SSH → xterm.js dengan backpressure: Rust berhenti membaca saat UI tertinggal
- [~] Input, resize, dan penutupan channel yang rapi
- [~] Integration test ke container OpenSSH. Sudah ada; belum dijalankan di CI

**M3. Host dan tab**
- [ ] Model profil dengan arti field yang sama seperti versi Java, ditulis atomic
- [ ] Impor `profiles.json` dan `known_hosts`; profil FTP dilewati dan disebutkan
- [ ] Panel host, form profil, multi-tab
- [ ] Satu koneksi dipakai bersama beberapa tab, jump host, keep-alive, reconnect.
  Jump host dan keep-alive sudah ada. Selesaikan dulu masalah satu tab yang tertinggal menahan semua tab di koneksi yang
  sama (ADR 0003)

> **Titik pakai pertama:** mulai sini aplikasi dipakai ke server staging, dengan password diketik manual.

**M4. Vault dan inject**
- [~] Baca/tulis format `vault.bin` versi 1, dengan test memakai vault buatan versi Java (berisi secret palsu).
  Membaca sudah; menulis belum
- [ ] Impor vault sebagai salinan. "Ingat di PC ini" dinyalakan ulang oleh user, tidak ikut diimpor
- [~] Dialog secret native untuk master password, password login, sudo, root, dan passphrase.
  Dialognya sudah ada dan dipakai untuk password login dan passphrase
- [ ] Auth dari vault, hotkey inject, auto-lock. Kunci manual tidak dibuka lagi oleh DPAPI sampai user memintanya

**M5. Siap dipakai harian**
- [ ] Warna environment, bingkai host sensitif, konfirmasi paste
- [~] Pengaturan font, tema, scrollback, transparansi.
  Tema gelap dan terang sudah ada, dikerjakan lebih awal atas permintaan user (tambahannya di luar plan ada di
  `CHANGELOG.md`). Font terminal, scrollback, dan penyimpanan transparansi belum
- [ ] Single instance
- [ ] Installer Windows

### MVP selesai kalau

- [ ] Dipakai 5 hari kerja berturut-turut untuk SSH harian, tanpa kembali ke versi Java selain untuk SFTP/edit file
- [ ] 3 server di 3 tab; `htop`, `vim`, `tmux`, dan resize tampil benar
- [ ] `sudo` dan `su -` berjalan lewat hotkey
- [ ] Host key yang berubah ditolak
- [ ] Jaringan diputus lalu disambung lagi: UI tidak macet dan reconnect berhasil
- [ ] Tab ditutup: channel dan koneksi ikut tertutup
- [ ] Secret uji tidak ditemukan di log, profil, config, maupun pesan IPC
- [ ] File di `%APPDATA%\TermUL` tidak berubah setelah impor
- [ ] Startup di bawah 2 detik (N1 di requirement lama)

### Kalau waktunya meleset

Potong dengan urutan ini: tema terang, pencarian di terminal, pengaturan transparansi (pakai nilai tetap), lalu installer
(pakai `.exe` hasil build). **Verifikasi host key, aturan secret, dan test vault tidak boleh dipotong.**

## Fase 2: File remote

- [ ] Panel SFTP: jelajah, upload/download, drag & drop, progress, batal, rename, mkdir, hapus, chmod
- [ ] Edit dengan editor lokal: unduh, pantau perubahan, upload otomatis
- [ ] Upload atomic, mode file dipertahankan, deteksi konflik, penjaga line ending
- [ ] Daftar file yang sedang diedit; upload yang gagal bisa diulang

**Selesai kalau:** transfer 500 MB bisa dibatalkan tanpa UI macet, dan file yang berubah di server tidak pernah tertimpa
tanpa konfirmasi.

## Fase 3: Pengganti versi Java

Diurutkan dari yang paling mungkin menghalangi pindah. Urutannya ditinjau ulang setelah MVP dipakai.

- [ ] Edit file root: backup, hook validasi, rollback
- [ ] Auto-sudo dengan semua guard di `SECURITY.md`, termasuk test spoofing
- [ ] Kunci profil sensitif saat kembali ke tab
- [ ] Terminal lokal: PowerShell, cmd, Git Bash, WSL
- [ ] Port forwarding local, remote, dynamic
- [ ] Split tab dan snippet
- [ ] Update aplikasi bertanda tangan

**Selesai kalau:** versi Java tidak dibuka selama 2 minggu. Setelah itu versi Java diarsipkan.

## Fase 4: macOS

- [ ] Keychain, dialog secret native, vibrancy, shortcut Cmd
- [ ] Uji xterm.js di WKWebView, build `.dmg`, signing dan notarization

Supaya tidak ada kejutan, build macOS dijalankan di CI sejak awal Fase 2.

## Fase 5: Android

- [ ] Uji kelayakan: connect, mengetik dengan keyboard HP, lalu kunci layar 10 menit
- [ ] Pilih UI Tauri atau Kotlin + Compose (inti Rust lewat UniFFI)
- [ ] Buat plan terpisah, termasuk Android Keystore, biometrik, dan cara memindahkan profil/vault

## Backlog

Dikerjakan hanya kalau terasa kurang setelah dipakai: FTP/FTPS, highlight teks, theme editor, gambar latar, upload
antar-server, ikuti folder terminal, lepas tab, shortcut yang bisa diganti, tray, run at startup, menu Explorer, layar
idle, streak, agent SSH, dan Linux.

Catatan agent SSH: pilihan `AGENT` di versi Java saat ini mencoba key default di `~/.ssh` lalu password, bukan agent
sungguhan. MVP meniru perilaku itu supaya profil lama tetap jalan.

## Risiko

| Risiko | Penanganan |
|---|---|
| WebView2 menghalangi Snap Layouts atau title bar | Diuji paling awal di Fase 0 (G1) |
| Password menjadi string JavaScript yang tidak bisa di-zero | Dialog native; secret tersimpan tidak pernah lewat IPC. Password yang diketik langsung di terminal tetap melewati xterm.js |
| `russh` masih 0.x dan belum seteruji MINA | Diuji di Fase 0, hanya dipakai di `termul-ssh`, versi dikunci |
| Output terminal dari server tidak tepercaya, dan UI-nya webview | CSP ketat, izin minimal, tulis clipboard lewat OSC 52 mati, link dibuka hanya setelah diklik |
| Perbaikan kecil di versi Java hilang | Test Java dibaca sebagai spesifikasi sebelum tiap modul ditulis |
| Dua vault berbeda isi selama masa transisi | Setelah M4, password baru diubah di versi Rust; impor ulang selalu meminta konfirmasi |
| Cakupan melebar | Fitur baru masuk backlog sampai MVP selesai |

## Keputusan terbuka

| # | Keputusan | Rekomendasi | Paling lambat |
|---|---|---|---|
| D1 | Framework UI | React, kecuali kamu lebih nyaman dengan yang lain | Sebelum M1 |
| D2 | Folder data | `%APPDATA%\TermUL-Rust` sampai versi Java diarsipkan | Sebelum M3 |
| D3 | Bentuk dialog secret native | Diputuskan: dialog Win32 sendiri (ADR 0003) | Selesai |
| D4 | Lisensi dan visibilitas repo | Privat dulu | Sebelum rilis pertama |

## Langkah berikutnya

1. Tinjau daftar **Masuk MVP**: adakah fitur harian yang kurang?
2. Nilai prototipe window di layar, berdampingan dengan versi Java (G1).
3. Coba SSH ke server staging dan periksa salinan vault (Fase 0 bagian B).
4. Lengkapi angka versi Java, putuskan G1–G5, lalu tulis ADR 0001.
