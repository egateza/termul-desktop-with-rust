# ADR 0005: Hotkey password, mengelola vault, dan satu aplikasi per folder data

- Status: Diterima; butir 1 diperluas oleh ADR 0022 (tombol selain hotkey)
- Tanggal: 2026-12-08

## Keputusan

1. **Password sudo dan root hanya dikirim lewat hotkey** (`Ctrl+Shift+P` dan `Ctrl+Shift+R`). Webview hanya menyebut tab dan
   jenisnya; Rust mengambil isinya dari vault dan menulisnya langsung ke channel SSH. Tombol yang ditahan tidak mengirim
   ulang, dan password tidak dikirim kalau tab-nya sempat terputus selama master password ditanyakan.
2. **Format vault yang ditulis tetap versi 1.** Vault hasil versi Rust bisa dibuka kode versi Java.
3. **"Ingat di PC ini" memakai DPAPI**, sama seperti versi Java, dan dinyalakan user di aplikasi ini. Opsi itu mati sendiri
   kalau vault diganti lewat impor.
4. **Kunci manual berlaku sampai user menekan "Buka vault"** atau mengisi master password. Selama itu key DPAPI tidak
   dipakai. Kunci otomatis 15 menit tidak begitu: dengan "Ingat di PC ini" vault terbuka lagi saat dibutuhkan.
5. **Password host yang dihapus ikut dihapus dari vault** tanpa membukanya. Versi Java meminta vault dibuka dulu.
6. **Satu aplikasi per folder data**, dijaga lock file. Aplikasi kedua membawa window yang sudah ada ke depan lalu keluar.
   Versi Java memakai socket lokal; di sini cukup penanda di window, jadi tidak ada port yang terbuka.
7. **Password host baru menunggu di memori Rust sampai form disimpan.** Webview hanya memegang id sementara dari form itu.
   Host disimpan lebih dulu, lalu semua password-nya ditulis sekaligus. Kalau form ditutup atau vault batal dibuka, isiannya
   dibuang. Kolom password di form tidak dipakai, karena isinya akan melewati webview.

## Konsekuensi

- (+) Password baru tidak perlu lagi diubah lewat versi Java.
- (−) Setelah password diubah di sini, isi kedua vault berbeda. Impor ulang menawarkan penggantian dengan jawaban default
  "tidak"; kalau disetujui, password yang hanya ada di sini hilang.
- (−) Hotkey yang ditekan saat server tidak sedang meminta password akan mengetik password itu di shell, terlihat di layar
  dan bisa masuk riwayat perintah. Sama seperti versi Java.
- (−) Hotkey ditangkap webview. Kalau webview sampai dikuasai, ia bisa meminta password dikirim ke shell lalu membaca
  tampilannya. Pengamannya CSP, tanpa konten remote, dan output server yang tidak pernah dirender sebagai HTML.
