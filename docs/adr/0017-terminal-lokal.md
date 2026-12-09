# ADR 0017: Terminal lokal lewat PTY, di daftar tab yang sama dengan SSH

- Status: Diterima
- Tanggal: 2026-12-10
- Terkait: ADR 0005 di repo Java (terminal lokal lewat pty4j)

## Konteks

Versi Java punya tab terminal lokal (ADR 0005 di repo Java): PowerShell, cmd, Git Bash, dan distro WSL di samping sesi
SSH, dengan tab, shortcut, tema, dan snippet yang sama. Versi Java juga punya profil terminal lokal buatan user (perintah,
folder awal, environment, tema). User meminta versi Rust tetap sederhana, tanpa pengaturan yang ribet.

Terminal lokal menjalankan proses di PC user. Proses itu tidak boleh menerima secret dari vault, dan webview tidak boleh
bisa menyuruh Rust menjalankan perintah sembarang.

## Keputusan

1. **PTY lewat `portable-pty`** (MIT): ConPTY di Windows, `forkpty` di macOS dan Linux. Dibungkus
   `termul_platform::pty`, karena rilis terakhirnya Feb 2025, supaya bisa diganti tanpa mengubah pemakainya. Lisensi
   dependensinya MIT, Apache-2.0, atau BSD-2-Clause.
2. **Hanya shell yang terdeteksi, tanpa profil buatan user.** Deteksinya port dari `LocalShells` versi Java, beserta
   test-nya (`termul_core::local_shell`):
   - Windows: PowerShell 7 kalau ada, Windows PowerShell, Command Prompt, Git Bash (`bin\bash.exe`, bukan mintty), dan
     distro WSL dari `wsl.exe --list --quiet` (tanpa distro milik Docker Desktop);
   - macOS dan Linux: `$SHELL` lalu `/etc/shells` sebagai login shell.

   Semua mulai di folder home. Distro WSL mulai di home Linux (`--cd ~`).
3. **Webview memilih shell lewat key** (`pwsh`, `cmd`, `wsl:Ubuntu`) dari daftar yang dideteksi Rust (`shell_list`),
   bukan lewat perintahnya. `shell_open` menolak key yang tidak ada di daftar itu.
4. **Satu daftar tab di Rust.** Tab lokal masuk ke `Sessions` yang sama dengan tab SSH, dengan host `None`. Input,
   ukuran, konfirmasi output (backpressure), tutup, dan snippet memakai command yang sama. Fitur yang butuh host menolak
   tab lokal:
   - `ssh_inject` menolaknya, jadi password dari vault tidak pernah dikirim ke proses lokal;
   - panel file dan remote edit juga menolaknya.

   Di terminal lokal hanya snippet untuk semua host yang berlaku.
5. **Siklus hidup proses.**
   - Saat tab ditutup, shell dihentikan dan PTY ditutup. Di Windows, menutup ConPTY ikut menutup proses yang masih
     terpasang di konsolnya, jadi tidak ada proses yatim.
   - Shell yang selesai sendiri (`exit`) menampilkan tombol Jalankan ulang (Enter juga bisa).
   - Tidak ada sambung ulang otomatis.
6. **Environment** diwarisi dari TermUL (variabel berisiko sudah dibuang di awal `main`), ditambah:
   - `TERM=xterm-256color`, `COLORTERM=truecolor`, dan `TERM_PROGRAM=TermUL`;
   - `LANG` UTF-8 di macOS dan Linux kalau belum ada;
   - `WSLENV`, supaya `COLORTERM` dan `TERM_PROGRAM` ikut ke distro WSL.
7. **Tanpa konfirmasi.** Menutup tab lokal dan `exit` di terminal lokal tidak ditanyakan. Versi Java bertanya saat tab
   ditutup hanya kalau ada perintah yang masih berjalan; deteksi itu belum dibawa.

## Konsekuensi

- (+) Shell lokal dan sesi SSH dalam satu aplikasi, dengan tab, tema, shortcut, pencarian, dan snippet yang sama.
- (+) Tidak ada command baru untuk input dan output; tab lokal mendapat backpressure yang sama dengan SSH.
- (−) TermUL kini bisa menjalankan proses lokal. Proses itu berjalan sebagai user yang sama tanpa elevasi, dan tidak
  pernah menerima secret.
- (−) Shell lain (misalnya MSYS2 atau Cygwin) dan pengaturan folder awal belum bisa dipilih. Kalau dibutuhkan, tambahkan
  ke deteksi, bukan sebagai pengaturan.
- (−) Tab lokal yang menjalankan perintah panjang ditutup tanpa pertanyaan.
