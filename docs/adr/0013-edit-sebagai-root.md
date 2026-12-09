# ADR 0013: Edit file root lewat sudo

- Status: Diterima
- Tanggal: 2026-12-08

## Konteks

Banyak file yang diedit di server milik root, misalnya konfigurasi nginx, systemd, dan `sudoers`. Sampai Fase 2, file seperti
itu hanya bisa dibuka sebagai Lihat saja (ADR 0012). Versi Java sudah bisa menyimpannya lewat sudo (`SudoWriter`), dengan
aturan di `docs/SECURITY.md` repo itu. File yang salah di sini bisa membuat server tidak bisa diakses, dan password sudo
adalah secret paling berharga di aplikasi ini.

## Keputusan

1. **Perilakunya sama dengan versi Java.** Isi baru ditulis lewat SFTP ke folder baru `/tmp/termul-<acak>` (mode 700,
   dibuat sebelum ada isinya, jadi tidak mungkin milik orang lain atau symlink). Lalu **satu** `sudo sh -c <script>`
   sebagai root: mengikuti symlink, membuat backup di `/var/backups/termul` (mode 700, 10 versi per file, 3 untuk file
   mulai 20 MB), memasang isi baru dengan pemilik, grup, dan mode file lama lewat file sementara di folder yang sama lalu
   `mv` (atomic), menjalankan hook validasi, dan mengembalikan backup kalau validasi gagal. Semuanya dalam satu sudo, jadi
   rollback tetap jalan walaupun yang rusak `sudoers`. Folder sementara selalu dihapus.
2. **Pemeriksaan konflik ada di dalam script root,** tepat sebelum backup dan pemasangan: ukuran dan waktu ubah file di
   server harus sama dengan versi yang terakhir dilihat user. Versi Java memeriksanya sebelum menjalankan sudo.
3. **Password sudo hanya lewat stdin** (`sudo -S -k -p ''`), tidak pernah di argumen perintah. `-k` membuat sudo selalu
   membaca password, jadi stdin tidak pernah sampai ke script. Salinan yang dikirim di-zero setelah terkirim. Password
   diambil dari vault seperti hotkey sudo; kalau tidak tersimpan, `sudo -n` dicoba dulu untuk server `NOPASSWD`, baru user
   diminta lewat dialog native, dan tidak disimpan. Password yang salah tidak dicoba lagi, supaya tidak memicu penguncian
   akun.
4. **Semua argumen script dikutip tunggal POSIX,** jadi nama file berisi `'`, `;`, `$(…)`, atau backtick tidak menjadi
   perintah. Ini diuji dengan file bernama seperti itu.
5. **Hook validasi** (bawaan: `nginx -t`, `sshd -t`, `visudo -c`, `apache2ctl configtest`) berjalan sebagai root, jadi hanya
   bisa diubah di `config.json` (`validationHooks`), tidak lewat webview. Pengaturan hanya menampilkannya.
6. **Sudo dipakai hanya kalau user memilihnya:** saat file yang tidak bisa disimpan user yang login dibuka, dialog native
   menanyakan "Edit sebagai root"; "Tidak" membukanya sebagai Lihat saja. Klik kanan → Edit sebagai root juga ada, dan
   bisa mengalihkan file yang sudah dibuka. Pilihan ini ikut tersimpan bersama perubahan yang belum terunggah.
7. **Output server di pesan kesalahan dipotong** (2000 karakter) dan ditampilkan sebagai teks biasa.
8. Untuk menjalankan perintah, `termul-ssh` mendapat `Connection::exec` tanpa PTY, dengan batas waktu dan batas output.
9. **File yang tidak bisa dibaca user yang login juga dibuka lewat sudo,** kalau user memilih Edit sebagai root, misalnya
   file bermode 600 yang dibuat dengan `sudo nano`. Satu `sudo` menyalinnya ke folder pribadi baru di `/tmp`, menyerahkan
   salinannya ke user yang login (`$SUDO_UID`, mode 600), dan mencatat ukuran dan waktu ubah file asli untuk pemeriksaan
   konflik. Salinannya diunduh lewat SFTP lalu dihapus. Ini tidak ada di versi Java; ditambahkan atas permintaan user.

## Konsekuensi

- Butuh shell POSIX, `sudo`, dan coreutils GNU (`stat -c`, `readlink -f`) di server, seperti versi Java. Server lain
  mendapat pesan kesalahan dan file-nya tidak berubah.
- Lihat saja tanpa sudo untuk file yang tidak bisa dibaca gagal dengan pesan yang menyarankan Edit sebagai root.
- Password yang diketik diminta lagi di setiap simpan, kecuali tersimpan di vault.
- Image test OpenSSH sekarang memasang `sudo` dengan user `dev` di `sudoers`.
