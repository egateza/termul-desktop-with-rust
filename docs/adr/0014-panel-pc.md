# ADR 0014: Panel file PC di samping panel server

- Status: Diterima
- Tanggal: 2026-12-09

## Konteks

User ingin panel file PC di samping panel server, seperti versi Java dan WinSCP, untuk menyalin dua arah dengan tombol atau
dengan menarik file. ADR 0011 poin 3 menetapkan bahwa webview tidak pernah menyebut path di PC; path lokal hanya datang dari
dialog native atau dari file yang dijatuhkan user. Panel PC tidak mungkin memenuhi aturan itu, karena webview-lah yang
menjelajah folder PC. Kalau webview suatu saat dibobol, misalnya lewat output server, ia bisa mencoba mengunggah file PC ke
server, membuka file, atau menghapusnya.

## Keputusan

1. **Panel PC berdampingan dengan panel server,** dinyalakan dari tombol di toolbar panel server dan disimpan di pengaturan
   (`fileLocalPanel`). Panel melebar dua kali lipat selama dua panel tampil. Dipilih user.
2. **Untuk panel PC, ADR 0011 poin 3 dilonggarkan:** webview boleh menyebut path di PC. Sebagai gantinya, dan atas pilihan
   user, folder data TermUL (config, vault, known_hosts, cache), data TermUL versi Java (`%APPDATA%\TermUL`,
   `%LOCALAPPDATA%\TermUL`), dan `~/.ssh` **dilindungi** oleh Rust: isinya tidak ditampilkan, file di dalamnya tidak
   diunggah atau dibuka, dan folder itu tidak bisa menjadi tujuan unduhan, ganti nama, atau folder baru. Saat sebuah folder
   diunggah, isi yang dilindungi dilewati dan disebutkan. Path dibandingkan setelah symlink diikuti dan tanpa membedakan
   huruf besar dan kecil.
3. **Membuka file PC memakai aturan ADR 0012:** program yang dikaitkan Windows, dan jenis yang dijalankan Windows tidak
   dibuka. File seperti itu bisa dibuka di Explorer.
4. **Menghapus file PC dikonfirmasi lewat dialog native** yang menyebut path-nya, lalu file dipindah ke Recycle Bin.
5. **Unggah dari panel PC tidak ditanya,** sama seperti unggah lewat dialog; menimpa tetap dikonfirmasi seperti biasa. Unduh
   dengan panel PC menyala langsung ke folder yang sedang dibuka di sana, tanpa dialog.
6. **Menarik antar panel memakai pointer event,** bukan drag & drop HTML, karena di Windows penanganan file dari Explorer
   membuat drag & drop HTML di dalam window tidak berjalan. File dari Explorer yang dijatuhkan ke panel PC tidak diunggah.

## Konsekuensi

- Webview yang dibobol bisa membaca isi folder PC dan mengunggah file selain yang dilindungi. Ini risiko yang diterima demi
  panel PC; perlindungan utamanya tetap CSP yang ketat dan output server yang tidak pernah dirender sebagai HTML.
- Bookmark folder PC, seperti di versi Java, belum ada.
