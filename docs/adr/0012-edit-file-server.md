# ADR 0012: Edit dan lihat file server di aplikasi lokal

- Status: Diterima
- Tanggal: 2026-12-08

## Konteks

Dari panel file (ADR 0011), user ingin membuka file server langsung, seperti di versi Java: file konfigurasi diedit di
editor PC lalu tersimpan ke server, sementara gambar dan dokumen cukup dilihat. Salinan lokalnya berisi data server, editor
dan aplikasi bawaan OS menjalankan apa yang diberikan kepadanya, dan upload mengubah server produksi.

## Keputusan

1. **Klik dua kali atau Enter:** file teks diedit; gambar, PDF, dokumen Office tanpa macro, media, dan arsip dilihat saja.
   File biner lain tidak dibuka. Edit dan Lihat saja juga ada di menu klik kanan.
2. **Bawaannya, file dibuka dengan program yang dikaitkan Windows dengan jenisnya** (`termul-platform::associated`),
   seperti klik dua kali di Explorer; ini diminta user. Dua pengaman: jenis yang dijalankan OS (daftar dari versi Java
   ditambah `PATHEXT`) dan file tanpa ekstensi tidak pernah dibuka lewat kaitan itu, dan program yang dikaitkan juga
   diperiksa, karena di Windows bawaan `.js` dikaitkan dengan `wscript.exe`. Program penjalan script (`wscript`,
   `mshta`, `powershell`, `cmd`, `python`, `node`, `msiexec`, `rundll32`, dan lainnya) ditolak. File seperti itu dibuka
   dengan editor, kecuali kalau isinya bukan teks (misalnya `.jar`): file seperti itu tidak dibuka sama sekali, dan user
   diminta mengunduhnya lalu membukanya dari Explorer. Jenis yang belum dikaitkan memunculkan dialog "Buka dengan" dari
   Windows.
   Pengaturan "Buka file server dengan: Editor" memakai editor untuk semua file; di mode itu, Lihat saja memakai program
   bawaan hanya untuk daftar jenis yang diizinkan (`open_copy`): gambar, PDF, dokumen tanpa macro, media, dan arsip.
   Salinan diberi tanda dari internet (`Zone.Identifier`), jadi Office membukanya di Protected View.
3. **Editor adalah program `.exe` yang dipilih user lewat dialog native,** atau yang ditemukan sendiri (VS Code,
   Notepad++, Sublime Text, lalu Notepad). Path-nya disimpan di `config.json` di luar `Settings`, karena `Settings` bisa
   diganti webview dan dengan begitu webview bisa menjalankan program apa pun. Editor dijalankan langsung, dengan path
   salinan sebagai argumen; file `.cmd`/`.bat` tidak diterima karena argumennya dibaca `cmd.exe`.
   Seperti versi Java, ada daftar editor berurutan dengan nama, mask, dan argumen (`{file}` untuk path salinan); file
   dibuka dengan editor pertama yang mask-nya cocok, dan semuanya ada di "Buka dengan". Argumen diteruskan tanpa shell.
   Karena daftarnya diisi lewat webview dan beberapa editor menerima opsi yang menjalankan perintah, setiap program dan
   argumen yang baru atau berubah ditampilkan di dialog native dan baru disimpan setelah disetujui user. Pengaturan lama
   yang hanya satu editor menjadi daftar berisi satu.
4. **Variabel `ELECTRON_*`, `NODE_*`, dan `VSCODE_*` dibuang saat aplikasi mulai,** dan sekali lagi saat editor
   dijalankan. Dengan `ELECTRON_RUN_AS_NODE`, VS Code menjalankan isi file sebagai JavaScript, dan `NODE_OPTIONS` bisa
   memuat script lain. Variabel itu terwarisi kalau TermUL dijalankan dari VS Code, misalnya lewat debugger. Ini ditemukan
   saat user mencoba fitur ini dari debugger: file server tidak terbuka, karena VS Code mencoba menjalankannya.
5. **Salinan ada di folder cache yang hanya bisa dibuka user ini** (ACL tanpa warisan dari folder induk), satu folder per
   file. Nama lokalnya dibersihkan dan ekstensinya dipertahankan. Path lokal tidak pernah datang dari webview.
6. **Perubahan dikenali dari waktu dan ukuran file, diperiksa setiap 500 ms,** bukan notifikasi OS, karena banyak editor
   menyimpan dengan mengganti file-nya. Isi file baru diunggah kalau SHA-256-nya berbeda dari yang terakhir disinkronkan.
7. **Upload tidak pernah menimpa versi yang belum dilihat user.** Ukuran dan waktu file di server dibandingkan dengan versi
   yang terakhir disinkronkan, sebelum dan sesudah isinya dikirim. Kalau berbeda, dialog native menanyakan apakah boleh
   ditimpa, dan persetujuannya hanya berlaku untuk versi yang sedang ada saat itu. Selebihnya upload sama dengan ADR 0011:
   atomic, mode dan grup dipertahankan, tidak mengubah pemilik.
8. **File yang aslinya tanpa CRLF tetap tanpa CRLF.** CRLF dari editor Windows diganti LF saat diunggah, dan user diberi
   tahu. Salinan lokal tidak diubah di bawah editor. Versi Java bertanya dulu; di sini langsung diganti, karena CRLF di file
   konfigurasi Linux hampir selalu kesalahan.
9. **File yang tidak bisa disimpan user yang login dibuka sebagai Lihat saja,** dan user diberi tahu. Ini diperiksa sebelum
   diedit dengan cara yang sama seperti upload. Edit sebagai root menunggu Fase 3.
10. **Perubahan yang belum terunggah tidak dihapus tanpa persetujuan.** Upload yang gagal bisa diulang dari daftar file yang
   diedit. Menutup tab terakhir sebuah host menghentikan upload berikutnya; salinan yang tersinkron dihapus. Yang belum
   terunggah, juga setelah aplikasi ditutup, muncul lagi di daftar saat aplikasi dibuka, dan hanya terkirim ke alamat yang
   sama dengan saat dibuka. Salinan Lihat saja dihapus saat tab terakhir host-nya atau aplikasi ditutup.
11. **Di atas 50 MB ditanyakan dulu, paling besar 512 MB per file, dan 50 file sekaligus.** File di atas 50 MB dibuka
    dan diunggah setelah user menyetujui dialog native, saat dibuka dan setiap kali disimpan: editor teks bisa lambat, dan
    setiap simpan mengunggah seluruh isinya. Upload yang ditolak menjadi "belum terunggah"; upload yang diminta user
    sendiri dari daftar file yang diedit tidak ditanyakan lagi.
    Diubah dari batas keras 50 MB atas permintaan user (2026-12-11). Isinya tetap dibaca utuh ke memori untuk
    dibandingkan dan diubah CRLF-nya, jadi batas 512 MB tetap ada; file yang lebih besar dipindah lewat Unduh dan Unggah.
12. **Bookmark folder disimpan di `bookmarks.json`:** satu daftar per host dan satu untuk semua host. Hanya path absolut,
    tanpa duplikat; daftar milik host yang sudah dihapus dibuang saat disimpan.

13. **Ikon file di panel diambil dari Windows,** sama dengan program yang akan membukanya: dari ekstensinya saja
    (`SHGetFileInfo` dengan `SHGFI_USEFILEATTRIBUTES`), jadi file-nya tidak dibaca dan pembuat ikon milik file itu tidak
    berjalan. File yang akan dibuka dengan editor memakai ikon editor. Ikon dikirim sebagai PNG dan ditampilkan lewat URL
    `blob:`, yang sudah diizinkan CSP. Ekstensi yang ditanyakan dibatasi bentuk dan jumlahnya.

14. **"Buka dengan" memakai daftar program yang direkomendasikan Windows** untuk jenis file itu (`SHAssocEnumHandlers`),
    tanpa penjalan script, ditambah "Program lain…" lewat dialog native yang juga menolak penjalan script. Webview hanya
    mengirim id dari daftar itu, dan Rust memeriksanya lagi. Pilihan "Selalu buka" disimpan di `config.json` per ekstensi,
    di luar `Settings`, dan default Windows tidak diubah; ini dipilih user. Program yang dipilih sendiri membuka file sebagai
    Edit, juga untuk file yang bukan teks. Jenis file mengikuti aturan Windows (`.env` berekstensi `env`), sama untuk
    ikon, pengaman, dan pilihan program. Jenis yang tidak direkomendasikan apa pun oleh Windows, termasuk file tanpa
    ekstensi, memakai daftar untuk file teks.

## Konsekuensi

- Perubahan di server dalam detik yang sama dengan ukuran yang sama tidak terlihat, karena SFTP versi 3 hanya memberi waktu
  sampai detik. Versi Java punya batas yang sama.
- Editor yang tidak terdaftar sebagai `.exe`, misalnya lewat `code.cmd`, harus dipilih langsung program aslinya.
- Konflik yang dibiarkan membuat salinan tetap tersimpan sampai user mengunggah atau membuangnya.
