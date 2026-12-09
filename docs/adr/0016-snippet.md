# ADR 0016: Snippet dikirim dari Rust

- Status: Diterima
- Tanggal: 2026-12-09

## Konteks

Snippet adalah perintah tersimpan yang ditempel ke terminal, seperti di versi Java (`SECURITY.md` bagian Snippet di repo
Java). Snippet bisa berisi perintah berbahaya, beberapa baris, dan variabel `${nama}` yang diisi saat dipakai. File
snippet juga bisa datang dari luar: versi Java, TermUL mobile, atau file ekspor orang lain. AGENTS.md meminta keputusan
keamanan ada di Rust, bukan di UI.

## Keputusan

1. **Format file sama dengan versi Java** (`snippets.json` version 2, juga dipakai TermUL mobile), ditambah
   `remembered`: nilai variabel terakhir per host (id profil). Format lama versi Java (`format: 1`) tetap dibaca. File
   yang rusak disisihkan sebagai `snippets.json.rusak`. Snippet bukan tempat secret: isinya teks biasa, dan form
   mengingatkannya.
2. **Karakter kontrol ditolak** di judul, perintah (kecuali baris baru), kategori, dan nilai variabel, saat disimpan,
   saat diimpor, dan sekali lagi saat dikirim. Snippet atau file impor tidak bisa menyelipkan escape sequence, misalnya
   `ESC[201~` untuk keluar dari bracketed paste, atau Enter tersembunyi. Satu snippet yang tidak valid membatalkan
   seluruh impor.
3. **UI hanya mengirim id snippet dan nilai variabel.** Command `snippet_send` di Rust membaca snippet dari file, mengisi
   variabel, memutuskan perlu konfirmasi atau tidak, membuat teksnya, lalu menulisnya langsung ke channel SSH tab itu.
   Webview tidak pernah menentukan byte yang dikirim ke shell lewat snippet.
4. **Yang dikonfirmasi dulu:** snippet berbahaya (ditandai user, atau cocok pola `rm -rf`/`rm -Rf`, `dd if=`, `mkfs`,
   `shutdown`/`reboot`/`poweroff`/`halt`, `chmod -R 777`, `DROP`/`TRUNCATE`); snippet beberapa baris di shell tanpa
   bracketed paste, karena baris awalnya langsung berjalan; dan snippet yang langsung berjalan di host sensitif, sama
   dengan aturan paste. Menyalin snippet berbahaya juga dikonfirmasi. Dialog konfirmasi menampilkan perintah yang
   variabelnya sudah diisi.
5. **Beberapa baris dibungkus bracketed paste** kalau shell memintanya (DECSET 2004), sehingga tidak ada baris yang
   berjalan sebelum Enter. Status mode itu dibaca dari xterm.js saat snippet dikirim.
6. **Cakupan host diperiksa lagi saat dikirim**, bukan hanya saat menu ditampilkan.
7. **Impor tidak menimpa.** Snippet dan kategori yang id-nya sudah ada dilewati. Folder data versi Java hanya dibaca.
   Ekspor tidak pernah berisi nilai variabel yang diingat per host.

## Konsekuensi

- (+) Perilaku dan file-nya sama dengan versi Java, jadi snippet lama langsung bisa dipakai.
- (+) Pola `rm -R` (R besar) kini dikenali; versi Java melewatkannya.
- (−) Daftar pola berbahaya bukan daftar lengkap. User tetap bisa menandai snippet lain sebagai berbahaya.
- (−) Nama variabel untuk kolom nilai bawaan di form dihitung juga di TypeScript, hanya untuk tampilan.
