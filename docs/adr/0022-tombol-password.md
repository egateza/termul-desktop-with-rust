# ADR 0022: Tombol password saat server memintanya

- Status: Diterima
- Tanggal: 2026-12-28
- Terkait: ADR 0005 (inject dan kelola vault), ADR 0023 (profil user)

## Konteks

ADR 0005 hanya mengizinkan password sudo dan root dikirim lewat hotkey, yang harus diingat user. Versi Java juga
menampilkan tombol di atas terminal saat server meminta password.

## Keputusan

1. **Tombol muncul saat baris kursor berupa prompt password sudo atau su**, dengan pola yang sama seperti versi Java
   (termasuk sudo-rs dan Bahasa Indonesia). Prompt lain, misalnya `user@host's password:`, tidak dikenali.
2. **Tombol hanya menawarkan; user yang mengirim.** Klik memakai command yang sama dengan hotkey (`ssh_inject`), jadi
   secret tetap tidak melewati webview. Ini bukan auto-sudo.
3. **Tombol hilang begitu diklik** sampai ada output berikutnya, supaya klik kedua tidak mengetik password di shell.
   Kalau dialognya dibatalkan atau pengirimannya gagal, tombolnya kembali.
4. **Tidak ada di terminal lokal**, saat tab tidak tersambung, atau saat host sensitif terkunci.
5. **User bisa memilih password lain** lewat panah di tombolnya: password lain milik host itu, atau milik profil user mana
   pun. Prompt sudo menawarkan password sudo dan login. Prompt su menawarkan password root host dan password login
   profil user, karena su bisa meminta password user lain. Kalau password bawaannya belum tersimpan, klik langsung
   membuka pilihannya. Pilihannya tidak diingat.
6. **Webview hanya menerima nama pemilik dan jenis password.** Rust hanya menerima host tab itu atau id profil user,
   jadi password milik host lain tidak bisa diminta lewat jalur ini.

## Konsekuensi

- (+) Tombol tampil hanya saat ada yang meminta password, jadi lebih kecil kemungkinannya salah kirim daripada hotkey.
- (−) Teks prompt berasal dari server dan bisa dipalsukan, termasuk oleh server lain yang dibuka lewat `ssh` di dalam
  tab. Dengan memilih profil user, password yang bukan milik host itu pun bisa terkirim. `Password:` juga dipakai
  program selain su. User tetap harus memastikan siapa yang meminta sebelum mengklik.
