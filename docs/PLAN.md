# Plan: TermUL versi Rust

- Status: Fase 1 berjalan atas permintaan user (ADR 0001), M1–M5 sebagian besar selesai. Dari syarat "MVP selesai
  kalau", 5 lolos lewat pengujian otomatis dan 2 sebagian; sisanya menunggu uji user. G1 dan G4
  masih menunggu konfirmasi user, dan G1 punya catatan risiko di layar laptop.
  Pekerjaan di luar plan atas permintaan user dicatat di `CHANGELOG.md`: perapian tampilan (ikon, tooltip, form, dropdown,
  dialog native bertema, wordmark), Pengaturan sebagai dialog, impor satu tombol, ekspor profil, kemajuan Tes koneksi,
  grup yang bisa ditutup, pratinjau font, shortcut yang bisa diganti, dan gambar latar terminal
- Tanggal: 2026-12-07, diperbarui 2026-12-08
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
| Terminal | `@xterm/xterm`: renderer WebGL saat latar terminal penuh, renderer DOM saat latarnya tembus atau bergambar (WebGL menebalkan huruf di atas latar transparan) |
| Async | `tokio` |
| SSH / SFTP | `russh` / `russh-sftp` |
| FTP / FTPS | `suppaftp` dengan `rustls` dan verifier sertifikat OS (ADR 0018) |
| API Windows | crate `windows` (DWM, DPAPI, window procedure) |
| Vault | `argon2`, `aes-gcm`, `zeroize` |
| Data | `serde` + JSON |
| Terminal lokal (Fase 3) | `portable-pty`, dibungkus trait karena rilis terakhirnya Feb 2025 |
| Lisensi dependensi | `cargo-deny` sejak commit pertama |

## Struktur

```
crates/
├─ termul-core/       profil, config, lokasi data, impor dari versi Java, ekspor profil, tema, gambar latar
├─ termul-vault/      format vault.bin, kunci dari OS lewat trait KeyProtector
├─ termul-ssh/        koneksi, auth, known_hosts, jump host
├─ termul-sftp/       operasi file, remote edit (Fase 2)
└─ termul-platform/   kode khusus OS: DWM, Snap, DPAPI, dialog native, dialog file, font, wallpaper, single instance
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
- [x] Catat angka pembanding versi Java: startup, RAM idle, RAM 5 tab, RAM dan CPU saat output deras.
  Hasilnya di tabel perbandingan di bawah. Jangan mengukur dengan
  menjalankan `TermUL.exe` kedua: saat start ia menulis ulang menu Explorer di registry walaupun `termul.home` diisi.
  Jalankan dari salinan JAR dengan opsi JVM dari `TermUL.cfg` dan `-Dtermul.home`; cara itu melewati penulisan registry

**A. Window (dikerjakan pertama)**

Kodenya sudah ada; `[~]` di bawah ini menunggu penilaian user di layar.

- [~] Title bar sendiri, resize dari tepi, seret, Snap Layouts saat hover tombol maximize.
  Tombol maximize sudah melapor sebagai `HTMAXBUTTON`; menu Snap-nya sendiri belum dilihat
- [~] Latar terminal tembus dengan teks solid, ditambah blur/acrylic/mica.
  Blur sempat berkedip saat window digeser: `Effect::Blur` dari Tauri memakai `AccentFlags = 2`. Sekarang blur dipasang
  `termul-platform` dengan flag 0 seperti versi Java: 465–490 lompatan per 4 detik menjadi 0, diukur per frame. Acrylic
  dan Mica tidak berkedip, tetapi acrylic tampil abu-abu rata selama window tidak aktif.
  Huruf terminal sempat terlihat tebal karena renderer WebGL di atas latar transparan; sejak 2026-12-08 latar tembus
  memakai renderer DOM
- [~] Maximize, restore, dan Snap tanpa kedip. Ukuran maximize dan restore sudah tepat
- [~] Pindah monitor 100% ↔ 125%. Ukuran logis dan area tombol tetap tepat; baru diuji dengan memindah window lewat API
- [~] xterm.js menerima output deras dari generator lokal, sambil window di-resize

Hasil ukur prototipe, build release, 2026-12-07 (RAM = working set privat semua proses, termasuk WebView2):

| Keadaan | Rust |
|---|---|
| Startup sampai UI siap, dihitung dari `main` | 0,6–1,1 detik |
| RAM 1 tab uji | 105 MB |
| RAM 5 tab uji | 111–135 MB |
| Output deras dari generator lokal | 12–14 MB/s, 141–144 fps, frame terlama 14 ms, 413 MB, sekitar 3 core |
| Output deras sambil di-resize | 6–12 MB/s, 83–135 fps, frame terlama 28 ms |

Perbandingan dengan versi Java, 2026-12-07. Diukur bergantian di PC yang sama, window 1100×700, data kosong, tab SSH ke
container yang sama. RAM dan output deras dua putaran, startup lima kali:

| Keadaan | Rust | Java |
|---|---|---|
| Dijalankan sampai window tampil | 0,6–0,8 detik (pertama kali 1,5) | 1,8–1,9 detik (pertama kali 4,8) |
| RAM tanpa tab | 100–103 MB | 174 MB |
| RAM 1 tab SSH | 104–111 MB | 185–186 MB |
| RAM 5 tab SSH | 118–123 MB | 188 MB |
| Commit 5 tab SSH | 238–241 MB | 207–208 MB |
| Output deras lewat SSH | 9,8–10,5 MB/s | 6,2 MB/s |
| RAM saat output deras | 219–241 MB | 395–509 MB |
| CPU saat output deras | 2,4–2,7 core | 1,7–1,8 core |

G3 sementara terpenuhi di semua skenario ini. Yang perlu diingat: versi Java pernah tercatat 128 MB saat dipakai
sehari-hari, dan prototipe yang diukur belum punya vault dan profil. Ukur ulang sebelum MVP dianggap selesai.

**B. SSH dan vault**

Keputusannya dicatat di ADR 0003.

- [~] `russh` ke container OpenSSH dan server staging: key, password, keyboard-interactive, satu jump host.
  Semua skenario lolos di container, termasuk host key berubah, Ctrl+C saat output deras, dan server membeku:
  `cargo test -p termul-ssh --test openssh -- --ignored` (butuh Docker). **Server staging menunggu user**, lewat panel
  host di aplikasi
- [~] Buka **salinan** `vault.bin` dengan master password, dan salinan `vault.bin.dpapi` lewat DPAPI.
  Lolos dengan vault berisi secret palsu yang dibuat kode versi Java. Password dari vault asli terbaca lewat
  aplikasi, dikonfirmasi user 2026-12-08. Jalur DPAPI dengan vault asli belum dicoba:
  `cargo run --example cek_vault -- <folder salinan>\vault.bin`
- [x] Dialog secret native: password diterima Rust tanpa melewati webview

**Syarat lanjut (semua harus lolos)**

| # | Syarat | Keadaan |
|---|---|---|
| G1 | Transparansi, blur, Snap, dan pindah DPI terasa lebih mulus daripada versi Java, dinilai berdampingan | Menunggu user. **Risiko:** di layar laptop (ditampilkan GPU Intel, WebView2 merender di NVIDIA) menggeser window masih sedikit kurang lancar daripada versi Java, walaupun sudah tidak ada gambar ulang terus-menerus. Uji `--force_low_power_gpu` menentukan langkah berikutnya |
| G2 | UI tetap responsif dan Ctrl+C tetap bekerja selama output deras | Lolos di pengujian otomatis |
| G3 | Total RAM (proses utama + semua WebView2) tidak lebih besar daripada versi Java di skenario yang sama | Lolos untuk prototipe |
| G4 | Semua skenario SSH dan vault di bagian B berhasil | Lolos dengan container dan vault palsu. Password dari vault asli terbaca (dikonfirmasi user 2026-12-08); skenario SSH di server staging menunggu user |
| G5 | Kamu nyaman membaca, mengubah, dan men-debug kode Rust-nya | Belum terpenuhi, risikonya diterima user (ADR 0001) |

G1 gagal = berhenti, karena alasan utama pindah hilang. Syarat lain yang gagal = cari penyebabnya dalam sisa waktu,
lalu putuskan. Hasilnya dicatat di ADR 0001.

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
| Inject password | Hotkey sudo `Ctrl+Shift+P` dan root `Ctrl+Shift+R`; bisa diganti di Pengaturan |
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
- [x] Cargo workspace, aplikasi Tauri, CI Windows: `fmt`, `clippy`, test, `cargo-deny`.
  Workspace dan aplikasi sudah ada. CI lolos di Windows dan Linux sejak 2026-12-08
- [x] CSP ketat, tanpa konten remote, izin Tauri seminimal mungkin.
  Diuji di build release: fetch, gambar, script, WebSocket, iframe, dan script inline diblokir
- [x] Window dari prototipe dirapikan ke `termul-platform`. Generator output untuk uji sudah dibuang
- [x] Log ke file, tanpa secret dan tanpa isi terminal. Hanya log dari crate TermUL yang ditulis

**M2. Satu terminal SSH**

Dibuat di Fase 0 bagian B dan sudah diuji ke container. Server staging tetap menunggu user (G4).

- [x] Koneksi dengan auth key/password dan verifikasi host key sejak awal (tidak ada mode "terima semua", termasuk saat dev)
- [x] Output SSH → xterm.js dengan backpressure: Rust berhenti membaca saat UI tertinggal
- [x] Input, resize, dan penutupan channel yang rapi
- [x] Integration test ke container OpenSSH, juga di CI

**M3. Host dan tab**
- [x] Model profil dengan arti field yang sama seperti versi Java, ditulis atomic.
  Bedanya: host yang masih dipakai sebagai jump host tidak bisa dihapus. Versi Java mengubah pemakainya menjadi koneksi
  langsung
- [x] Impor `profiles.json` dan `known_hosts`; profil FTP dilewati dan disebutkan. Sejak FTP/FTPS (2026-12-10) profil FTP
  ikut diimpor.
  Host yang sudah ada tidak diubah, dan host yang sudah dikenal tidak mendapat host key tambahan. Diuji dengan data palsu
- [x] Panel host, form profil, multi-tab
- [~] Satu koneksi dipakai bersama beberapa tab, jump host, keep-alive, reconnect.
  Jump host, keep-alive, dan reconnect (tombol atau Enter) sudah ada; koneksi bersama belum. Selesaikan dulu
  masalah satu tab yang tertinggal menahan semua tab di koneksi yang sama (ADR 0003).
  Keep-alive sudah bernama `keepalive@termul` seperti versi Java (2026-12-08): keep-alive bawaan `russh` dimatikan, dan
  setiap koneksi, termasuk jump host, punya task yang tiap 10 detik mengirim request itu (`termul-ssh/src/keepalive.rs`).
  Jawaban apa pun, termasuk `REQUEST_FAILURE`, tanda hidup; 3 kali berturut-turut tanpa jawaban berarti putus. Task
  berhenti bersama koneksinya. Diuji dengan unit test hitungan, integration test server di-pause (aplikasi mendeteksi
  putus dalam 40 detik lalu reconnect), dan log sshd container yang memuat `rtype keepalive@termul`

> **Titik pakai pertama:** mulai sini aplikasi dipakai ke server staging. Password bisa diketik manual atau diambil
> dari vault yang diimpor.

**M4. Vault dan inject**
- [x] Baca/tulis format `vault.bin` versi 1, dengan test memakai vault buatan versi Java (berisi secret palsu).
  Vault yang ditulis versi Rust juga sudah dibuka dengan kode versi Java
- [x] Impor vault sebagai salinan. "Ingat di PC ini" dinyalakan ulang oleh user, tidak ikut diimpor.
  Impor sudah berjalan, juga dengan vault asli (ADR 0004, dikonfirmasi user 2026-12-08)
- [x] Dialog secret native untuk master password, password login, sudo, root, dan passphrase.
  Sejak 2026-12-08 warnanya mengikuti tema, dengan penjaga kontras supaya peringatan tetap terbaca (ADR 0008)
- [x] Auth dari vault, hotkey inject, auto-lock. Kunci manual tidak dibuka lagi oleh DPAPI sampai user memintanya.
  Diuji dengan `sudo` dan `su` di container (ADR 0005)

**M5. Siap dipakai harian**
- [x] Warna environment, bingkai host sensitif, konfirmasi paste
- [x] Pengaturan font, tema, scrollback, transparansi.
  Tema gelap dan terang sudah ada, dikerjakan lebih awal atas permintaan user (tambahannya di luar plan ada di
  `CHANGELOG.md`)
- [x] Cari di terminal (`Ctrl+F`)
- [x] Single instance
- [~] Installer Windows. Dibuat dan diterbitkan dengan `tools/release.ps1` (`docs/RELEASE.md`); pemasangannya berhasil
  dicoba user 2026-12-09. Tersisa: installer belum bertanda tangan

### MVP selesai kalau

- [ ] Dipakai 5 hari kerja berturut-turut untuk SSH harian, tanpa kembali ke versi Java selain untuk SFTP/edit file
- [ ] 3 server di 3 tab; `htop`, `vim`, `tmux`, dan resize tampil benar
- [~] `sudo` dan `su -` berjalan lewat hotkey.
  Inject dari vault terbukti di container (2026-12-08): password sudo palsu masuk ke `read -s` lewat Ctrl+Shift+P.
  `sudo` dan `su -` sungguhan menunggu uji user di server staging
- [x] Host key yang berubah ditolak.
  Diuji lewat aplikasi ke container (2026-12-08): koneksi ditolak dengan pesan dan kedua fingerprint, tidak ada sesi di
  server, password tidak dikirim, dan `known_hosts` tidak berubah. Juga ada integration test-nya
- [x] Jaringan diputus lalu disambung lagi: UI tidak macet dan reconnect berhasil.
  Diuji dengan container yang di-pause (2026-12-08): UI tetap menjawab dalam 4 ms, putus terdeteksi dalam 40 detik
  (keep-alive), lalu Enter menyambung lagi dan shell berjalan
- [x] Tab ditutup: channel dan koneksi ikut tertutup.
  Diuji lewat aplikasi (2026-12-08): proses `sshd` untuk sesi itu hilang dari container setelah tab ditutup
- [x] Secret uji tidak ditemukan di log, profil, config, maupun pesan IPC.
  Diuji 2026-12-08 dengan master password, password login, dan password sudo palsu yang dipakai sungguhan (buat vault,
  login, inject): tidak ada dalam bentuk teks, UTF-16, maupun base64 di semua file data, log, dan rekaman IPC (semua
  request dan response ke Rust lewat DevTools). Aliran output terminal tidak ikut terekam; isinya diperiksa di layar
- [~] File di `%APPDATA%\TermUL` tidak berubah setelah impor.
  Dengan folder versi Java palsu, isi semua file-nya sama persis sebelum dan sesudah impor (2026-12-08). Folder asli
  menunggu konfirmasi user, karena test tidak boleh membuka data asli
- [x] Startup di bawah 2 detik (N1 di requirement lama).
  Build release, 2026-12-08, data palsu 3 host: 0,5 detik dari dijalankan sampai window tampil (5 putaran), dan 0,9 detik
  saat pertama kali dengan folder WebView2 kosong. Bukan start pertama setelah PC dinyalakan

### Kalau waktunya meleset

Potong dengan urutan ini: tema terang, pencarian di terminal, pengaturan transparansi (pakai nilai tetap), lalu installer
(pakai `.exe` hasil build). **Verifikasi host key, aturan secret, dan test vault tidak boleh dipotong.**

## Fase 2: File remote

- [x] Panel SFTP: jelajah, upload/download, drag & drop, progress, batal, rename, mkdir, hapus, chmod.
  Dimulai 2026-12-08 atas permintaan user, sebelum pemakaian 5 hari di Fase 1 selesai. Dibagi dua tahap:
  - [x] Jelajah dan unduh: panel di samping terminal (`Ctrl+Shift+F`), saring, urutkan, unduh file dan folder dengan
    progress, batal, dan konfirmasi menimpa. Diuji otomatis dan lewat aplikasi ke container OpenSSH; user memutuskan
    2026-12-08 bahwa itu cukup, tanpa uji khusus di staging. Lihat ADR 0011
  - [x] Upload dan kelola: upload, rename, mkdir, hapus, chmod, menu klik kanan, salin path. Upload-nya atomic dan menolak
    file yang pemiliknya akan berubah (ADR 0011). Diuji otomatis dan lewat aplikasi ke container OpenSSH
  - [x] Drag & drop dari Explorer: berhasil dicoba user di layar 2026-12-09
- [x] Edit dengan editor lokal: unduh, pantau perubahan, upload otomatis. Klik dua kali file teks membukanya dengan
  program yang dikaitkan Windows, atau editor pilihan user; jenis yang dijalankan Windows selalu dengan editor (ADR 0012). Diuji otomatis dan lewat aplikasi dengan editor tiruan; berhasil dicoba user
  dengan editor sungguhan 2026-12-09
- [x] Upload atomic, mode file dipertahankan, deteksi konflik, penjaga line ending. Konflik diperiksa sebelum dan sesudah
  isinya dikirim; CRLF dari editor diganti LF kalau file aslinya tanpa CRLF (ADR 0012)
- [x] Daftar file yang sedang diedit; upload yang gagal bisa diulang, juga setelah aplikasi ditutup dan dibuka lagi
- [x] Lihat saja: buka salinan sementara dengan aplikasi bawaan, tanpa upload. Hanya jenis file yang diizinkan yang dibuka
  aplikasi bawaan; gambar dan PDF berhasil dicoba user 2026-12-09
- [x] Bookmark folder, per host dan bersama (`Ctrl+D` menambah folder yang sedang dibuka)

**Selesai kalau:** transfer 500 MB bisa dibatalkan tanpa UI macet, dan file yang berubah di server tidak pernah tertimpa
tanpa konfirmasi. Pembatalan diuji dengan file 143 MB; user memutuskan 2026-12-08 bahwa uji 500 MB tidak perlu karena
hasilnya sama. Konflik diuji otomatis dan lewat aplikasi (ADR 0012).

## Fase 3: Pengganti versi Java

Diurutkan dari yang paling mungkin menghalangi pindah. Urutannya ditinjau ulang setelah MVP dipakai.

Hasil audit paritas dengan versi Java (2026-12-09). User ingin versi Rust tetap sederhana: perilaku Java ditiru dengan satu
perilaku bawaan, tanpa pengaturan atau tampilan baru.

- [x] Shortcut tab, dengan bawaan versi Java: tutup tab (Ctrl+Shift+W, lewat konfirmasi yang sama dengan tombol ✕), tab
  berikutnya/sebelumnya (Ctrl+Tab, Ctrl+Shift+Tab, berputar di ujung), duplikat tab (Ctrl+Shift+D), sambung ulang
  (Ctrl+F5, juga saat masih tersambung), dan Ctrl+1–9 ke tab ke-N. Ctrl+1–9 tetap dan tidak bisa diganti, supaya daftar
  shortcut tidak bertambah sembilan baris. Diuji 2026-12-09 lewat aplikasi ke container OpenSSH: semua tombol bekerja
  juga saat fokus di terminal, sambung ulang mengganti proses `sshd` lama tanpa tab dianggap berakhir, dan menutup tab
  yang tersambung menampilkan konfirmasi
- [x] Menu klik kanan tab: Duplikat, Sambung ulang, Tutup, Tutup tab lain, Tutup tab di kanan (dua yang terakhir hanya
  tampil kalau ada tabnya), dengan shortcut di sampingnya. Seperti versi Java, tab-nya dipilih dulu, dan beberapa tab
  yang ditutup sekaligus cukup dikonfirmasi sekali dengan daftar sesi, transfer, dan edit yang masih aktif. Diuji
  2026-12-09 lewat aplikasi ke container OpenSSH: tab di kanan tertutup beserta sesinya di server, konfirmasi satu dan
  beberapa tab, Batal kembali ke terminal, serta panah dan Esc di menu
- [x] Klik kanan di terminal seperti versi Java: salin lalu hapus seleksi kalau ada teks terpilih, tempel kalau tidak.
  Shift+klik kanan dan program yang memakai mouse (htop, mc) tetap menerima klik kanan. Tempel lewat penjaga paste host
  sensitif yang sama dengan Ctrl+Shift+V. Clipboard dibaca Rust (`clipboard_text`, Win32 di `termul-platform`), karena
  `navigator.clipboard.readText()` membuat WebView2 menanyakan izin setiap kali. Diuji 2026-12-09 lewat aplikasi ke
  container OpenSSH: salin, tempel lalu Enter membuat file di server, Shift+klik kanan tidak menempel, tanpa jendela izin
- [x] Konfirmasi `exit`/`logout` lalu Enter, dan Ctrl+D di prompt kosong, dengan heuristik `ExitGuard` versi Java beserta
  test-nya (prompt psql, mysql, redis, dan python tidak dianggap shell). Batal setelah `exit` mengosongkan baris dengan
  Ctrl+U. Hanya saat tersambung dan di layar normal (bukan vim/less). Diuji 2026-12-09 lewat aplikasi ke container
  OpenSSH: `echo exit` tidak ditanyakan, Batal membiarkan sesi tetap berjalan dengan baris bersih, Keluar mengakhiri sesi
- [x] Sambung ulang otomatis saat koneksi putus, bertahap seperti `Reconnector` versi Java: langsung, lalu setelah 15
  detik, lalu setelah 30 detik, lalu berhenti dan kembali ke tombol Sambung lagi. Rust menandai `lost` hanya untuk sesi
  yang sudah tersambung lalu putus karena error, jadi `exit`, tab ditutup, dan gagal sejak awal tidak memicunya; host key
  yang berubah tidak dicoba lagi. Selama hitung mundur, Enter atau tombol Sambung sekarang langsung mencoba. Diuji
  2026-12-09 lewat aplikasi ke container OpenSSH: proses sesi dimatikan di server lalu tab tersambung lagi sendiri, dan
  dengan container di-pause hitung mundur 15 detik tampil lalu tersambung setelah container jalan lagi

Fitur Fase 3 lainnya:

- [~] Edit file root: backup, hook validasi, rollback. Lewat sudo seperti versi Java (ADR 0013). Diuji otomatis dan lewat
  aplikasi ke container OpenSSH; menunggu dicoba user di server sungguhan
- [ ] Auto-sudo dengan semua guard di `SECURITY.md`, termasuk test spoofing
- [~] Kunci profil sensitif saat kembali ke tab, seperti `SensitiveLock` versi Java: terminal host sensitif yang dipakai
  lagi setelah user pindah ke tab lain atau aplikasi lain minimal 1,5 detik terkunci sampai Enter (Enter-nya tidak
  dikirim). Selama terkunci semua input ditelan kecuali shortcut aplikasi, Ctrl+Tab, Ctrl+1–9, dan Alt+F4. Sidebar,
  dialog di halaman, dan dialog native aplikasi ini (password, pilih file) tidak mengunci; untuk yang terakhir Rust
  menghitung dialog yang sedang tampil (`native_dialog_open`). Diuji 2026-12-09 lewat aplikasi ke container OpenSSH:
  ketikan saat terkunci tidak sampai ke server, pindah tab 0,3 detik dan klik sidebar tidak mengunci, blur window
  mengunci, Ctrl+Tab tetap jalan. Menunggu user mencoba pindah aplikasi sungguhan (Alt+Tab) dan dialog password
- [~] Terminal lokal: PowerShell, cmd, Git Bash, WSL (ADR 0017). Shell terdeteksi otomatis seperti `LocalShells` versi
  Java (PowerShell 7, Windows PowerShell, Command Prompt, Git Bash, distro WSL tanpa Docker Desktop; `$SHELL` dan
  `/etc/shells` di macOS/Linux), tampil di bagian "Terminal lokal" di atas daftar host (bisa dilipat), tanpa profil buatan user.
  PTY lewat `portable-pty` (ConPTY) di `termul-platform`. Tab lokal memakai daftar tab, input, backpressure, dan
  snippet (hanya lingkup semua host) yang sama dengan SSH; password dari vault, panel file, dan konfirmasi `exit` tidak
  ada di tab lokal, dan Rust menolak inject ke tab lokal. Diuji 2026-12-10 lewat aplikasi: kelima shell di PC ini
  menjalankan perintah dengan `COLORTERM=truecolor` (WSL lewat `WSLENV`, mulai di `/home`), `exit` menampilkan
  Jalankan ulang lalu Enter menjalankannya lagi, dan menutup tab yang sedang menjalankan `ping -t` menghentikan cmd,
  ping, dan conhost tanpa sisa. Menunggu dicoba user. Konfirmasi tutup saat ada perintah yang masih berjalan (versi
  Java) belum dibawa
- [~] FTP/FTPS (ADR 0018): profil dengan jenis protokol, panel file yang sama dengan SFTP, sertifikat FTPS diverifikasi
  dan diingat seperti host key, password di vault. Dipindah dari Backlog atas permintaan user 2026-12-10, dikerjakan
  bertahap. Tahap 1 selesai 2026-12-10: protokol di form (FTPS, FTPS implisit, FTP biasa dengan peringatan dan
  konfirmasi native), profil FTP dari Java ikut diimpor, tab FTP hanya panel file, sertifikat FTPS ditanyakan lewat
  dialog native sebelum password lalu disimpan di `ftps_known_certs`, sertifikat yang berubah ditolak, "Lupakan
  sertifikat FTPS" di menu dan detail host, lalu lihat isi folder, unduh, unggah (file sementara lalu rename), folder
  baru, ganti nama, chmod, dan hapus. Diuji dengan integration test ke vsftpd (`--test vsftpd`: FTPS eksplisit dengan
  `require_ssl_reuse`, FTPS implisit, FTP biasa, password salah, sertifikat berubah, upload dibatalkan), dan lewat
  aplikasi ke container yang sama. Menunggu dicoba user ke server FTP sungguhan. Tahap 2 dikerjakan 2026-12-16 atas
  permintaan user: buka, edit, Lihat saja, dan "Buka dengan" untuk host FTP memakai alur edit SFTP (ADR 0012), dengan
  upload atomic yang menolak menimpa versi yang belum dilihat user dan mempertahankan mode lewat `SITE CHMOD`. Folder
  yang menolak file baru membuat file dibuka sebagai Lihat saja; "Edit sebagai root" tidak ada untuk host FTP. Diuji
  dengan integration test ke vsftpd (`edit_lewat_ftp_tidak_menimpa_perubahan_orang_lain`) dan ulang test SFTP ke
  OpenSSH; menunggu dicoba user lewat aplikasi. Perbaikan 2026-12-16 dari uji user ke server sungguhan: server yang
  punya `MLST` menjawab dengan path lengkap, yang tadinya ditolak parser sehingga unduh dan buka file gagal dengan
  "Tidak ditemukan". Diuji dengan unit test (`jawaban_mlst_dengan_path_lengkap_tetap_terbaca`); vsftpd tidak punya
  `MLST`, jadi tidak tercakup integration test
- [~] Salin antar-server ("Unggah ke") dan menu Buka, seperti versi Java (ADR 0019). Dipindah dari Backlog atas
  permintaan user 2026-12-16, saat fokus menyamakan FTP dengan versi Java; berlaku untuk SFTP dan FTP. Menu klik kanan
  file kini dimulai dengan Buka (sama dengan klik dua kali), dan "Unggah ke" mendaftar panel file tab lain yang
  tersambung beserta foldernya. Isi file mengalir langsung dari server sumber ke server tujuan lewat pipa memori 256 KB,
  dengan konfirmasi native (peringatan untuk host sensitif), konfirmasi menimpa, file sementara lalu rename, mode file
  sumber untuk file baru, dan pembatalan yang menghapus file sementara. Salinan ke tempatnya sendiri atau folder ke dalam
  dirinya sendiri ditolak. Diuji dengan integration test FTP ke vsftpd (`salin_antar_server_lewat_ftp`,
  `salin_antar_server_yang_dibatalkan_tidak_meninggalkan_file_sementara`) dan SFTP ke OpenSSH
  (`salin_antar_server_lewat_sftp`); menunggu dicoba user lewat aplikasi
- [ ] Port forwarding local, remote, dynamic
- [ ] Split tab
- [x] Snippet seperti versi Java (ADR 0016): menu di terminal per favorit dan kategori, dengan pencarian, dibuka dan
  ditutup dengan `Ctrl+Shift+Space` atau tombol Snippet mengambang. Tombolnya transparan sampai ditunjuk, bisa diseret
  ke sudut lain, punya menu klik kanan, dan bisa disembunyikan lewat Pengaturan > Terminal. Variabel `${nama}` diingat
  per host. Kelola snippet (`Ctrl+Shift+S`, juga tombol Snippet di panel kiri) dengan kategori, urutan, cakupan host,
  impor dari versi Java atau file, dan ekspor. Snippet berbahaya, beberapa baris di shell tanpa bracketed paste, dan
  yang langsung berjalan di host sensitif dikonfirmasi dulu; teksnya dibuat dan dikirim Rust. Diuji 2026-12-09 lewat
  aplikasi ke container OpenSSH: impor dari `snippets.json` versi Java palsu, ubah dan simpan, kategori, pratinjau
  ekspor, variabel terisi dan diingat, `rm -rf` baru terkirim setelah disetujui, dua baris menunggu Enter, snippet host
  lain tidak tampil. Impor dari salinan `snippets.json` versi Java milik user juga berhasil (5 snippet, 3 kategori),
  setelah `null` yang ditulis versi Java di `appliesTo` diterima. Tombol mengambang juga diuji ke container: menu dibuka
  di dekat tombol tanpa menutupinya, seret tersimpan sebagai `snippetCorner`, geseran kecil tetap dianggap klik, klik
  kedua atau shortcut yang sama menutup menu, dan tombol yang disembunyikan tampil lagi lewat Pengaturan. Berhasil
  dicoba user ke server sungguhan 2026-12-09
- [~] Update aplikasi bertanda tangan (ADR 0015). Tombol Perbarui di dialog update mengunduh installer dari rilis,
  memeriksa tanda tangan yang terikat ke nomor versinya, lalu memasangnya dalam mode passive dan membuka TermUL lagi.
  `release.ps1` menandatangani dan mengunggah `.sig` serta `latest.json`. Diuji 2026-12-09 dengan build uji dan server
  lokal: 0.2.0 → 0.2.1 terpasang dan terbuka lagi sendiri; alamat di luar rilis, installer lama berlabel versi baru, dan
  installer yang diubah ditolak. Tersisa: kunci asli dibuat user, lalu update sungguhan dari rilis berikutnya

**Selesai kalau:** versi Java tidak dibuka selama 2 minggu. Setelah itu versi Java diarsipkan.

## Fase 4: macOS

- [ ] Keychain, dialog secret native, vibrancy, shortcut Cmd
- [ ] Uji xterm.js di WKWebView, build `.dmg`, signing dan notarization. Build `.dmg` dikerjakan lebih awal atas
  permintaan user 2026-12-16 (ADR 0021): workflow `macos.yml` membangun `.dmg` universal untuk setiap rilis dan
  mengunggahnya ke rilis yang sama, ditandatangani ad-hoc, tanpa update dari aplikasi. Tersisa: signing dan notarization
  dengan sertifikat Apple, update dari aplikasi, dan uji xterm.js di WKWebView

Supaya tidak ada kejutan, build macOS dijalankan di CI sejak awal Fase 2.

## Fase 5: Android

- [ ] Uji kelayakan: connect, mengetik dengan keyboard HP, lalu kunci layar 10 menit
- [ ] Pilih UI Tauri atau Kotlin + Compose (inti Rust lewat UniFFI)
- [ ] Buat plan terpisah, termasuk Android Keystore, biometrik, dan cara memindahkan profil/vault

## Backlog

Dikerjakan hanya kalau terasa kurang setelah dipakai: highlight teks, theme editor, ikuti folder terminal, dua panel file (lokal dan server), lepas tab, tray, run at startup, menu Explorer, layar
idle, streak, agent SSH, dan Linux.

Perapian kecil yang tertunda: efek hover di tombol dialog native, ellipsis di teks dropdown yang terlalu panjang, Tes untuk
isian form yang belum disimpan, pesan di window kalau UI gagal dimuat, grup bersarang di panel host, shortcut di dalam
Kelola host yang bisa diganti, gambar latar yang ikut berganti saat wallpaper desktop diganti, dan pengaturan GPU
(Otomatis / Hemat daya / Performa tinggi) kalau uji `--force_low_power_gpu` membuktikan bedanya.

Shortcut yang bisa diganti dan gambar latar terminal sudah dikerjakan lebih awal atas permintaan user (lihat
`CHANGELOG.md`). Begitu juga pencarian dan sakelar aktif/nonaktif di daftar shortcut, bell terminal (suara dan layar
bergetar), serta konfirmasi sebelum menutup tab atau TermUL, yang meniru versi Java.

Dari audit paritas, sengaja tidak dibuat dulu supaya tetap sederhana: tombol "Ke bawah" di terminal, pilihan bentuk
kursor, cari host cepat, menu klik kanan di panel host, ganti nama tab, ganti dan lupa master password, monitor CPU/RAM,
gaya tombol panel host, animasi, laporan bug, dan riwayat aktivitas.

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
| Dua vault berbeda isi selama masa transisi | Password baru diubah di versi Rust. Vault yang berbeda hanya diganti setelah konfirmasi |
| Cakupan melebar | Fitur baru masuk backlog sampai MVP selesai |
| Warna dialog native datang dari webview, padahal dialog itu dipakai untuk peringatan keamanan | Hanya warna yang dikirim; palet yang kontrasnya kurang diganti palet bawaan (ADR 0008) |
| Gambar latar dibaca dari disk dan dikirim ke webview | Path hanya dari config, isinya hanya kalau memang gambar, CSP cukup ditambah `img-src blob:` (ADR 0009) |
| Laptop dua GPU: WebView2 merender di NVIDIA, layar internal ditampilkan Intel | Tidak ada animasi yang menggambar ulang terus-menerus (diukur lewat tracing); panel penuh tanpa efek latar. Sisa bedanya di layar internal belum tuntas |

## Keputusan terbuka

| # | Keputusan | Rekomendasi | Paling lambat |
|---|---|---|---|
| D1 | Framework UI | Diputuskan: React | Selesai |
| D2 | Folder data | Diputuskan: `%APPDATA%\TermUL-Rust` sampai versi Java diarsipkan | Selesai |
| D3 | Bentuk dialog secret native | Diputuskan: dialog Win32 sendiri (ADR 0003), digambar mengikuti tema (ADR 0008) | Selesai |
| D4 | Lisensi dan visibilitas repo | Diputuskan user 2026-12-08: publik, lisensi MIT | Selesai |

## Langkah berikutnya

Pekerjaan kode (disepakati user 2026-12-09, FTP/FTPS disisipkan 2026-12-10): lima task paritas versi Java di Fase 3
sesuai urutannya, lalu kunci profil sensitif (selesai), terminal lokal (selesai), FTP/FTPS, port forwarding, split tab,
dan terakhir auto-sudo.

Uji oleh user:

Pemeriksaan otomatis syarat MVP sudah dijalankan 2026-12-08 (hasilnya di bagian "MVP selesai kalau").

1. User: nilai window berdampingan dengan versi Java (G1), termasuk di layar laptop dengan
   `--force_low_power_gpu` (lihat catatan risiko di G1).
2. User: coba skenario SSH lain di server staging: key, keyboard-interactive, dan jump host (G4).
3. User: coba hotkey sudo/root di server staging, lalu pasang lewat installer.
   Sekalian lihat tampilan baru (ikon, form, dropdown, dialog password) di tema yang dipakai sehari-hari.
4. Ukur ulang RAM dengan 1 dan 5 tab SSH. Tanpa tab sudah diukur 2026-12-08: 94–106 MB (prototipe 100–103 MB, versi Java
   174 MB).
5. User: pastikan isi `%APPDATA%\TermUL` asli tidak berubah setelah impor dari aplikasi (syarat MVP terakhir yang
   menyangkut data asli).
6. Masa uji pakai 5 hari kerja.
7. Koneksi bersama beberapa tab (M3) tidak menghalangi uji pakai, karena setiap tab sudah punya koneksi sendiri.
