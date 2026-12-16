# ADR 0019: Salin antar-server lewat memori

- Status: Diterima
- Tanggal: 2026-12-16
- Terkait: ADR 0011 (panel file), ADR 0018 (FTP), `SftpPanel.copyFrom` dan `RemoteCopyTest` di repo Java

## Konteks

Versi Java punya "Upload ke" di menu klik kanan panel file: file atau folder disalin langsung ke folder yang sedang
dibuka di panel server lain, tanpa diunduh dulu ke PC. User meminta versi Rust menyamakannya, untuk SFTP dan FTP.

Isi file melewati aplikasi, dan penulisannya mengubah server tujuan, yang bisa server produksi.

## Keputusan

1. **Isi mengalir lewat pipa di memori**, dibatasi 256 KB (`tokio::io::duplex`), tanpa salinan di disk lokal. Server
   sumber dibaca dengan pembaca unduh yang sudah ada, dan server tujuan ditulis dengan jalur upload yang sudah ada
   (trait `Put`). Aturan tulisnya sama dengan upload: file sementara lalu rename, tidak menimpa tanpa persetujuan, mode
   file lama dipertahankan. File baru memakai mode file sumber, seperti versi Java.
2. **Sumber yang berhenti di tengah jalan tidak menghasilkan file terpotong.** Akhir pipa sebelum sumbernya selesai
   dibaca menjadi kesalahan bagi upload, jadi file sementaranya dihapus dan tidak di-rename.
3. **Dikonfirmasi lewat dialog native** dengan host dan folder sumber, item yang disalin, serta host, alamat, dan folder
   tujuan, dengan jawaban bawaan "Tidak". Host tujuan yang sensitif (`needs_guard`) diberi peringatan. File yang sudah ada
   ditanyakan lagi sebelum ditimpa.
4. **Tujuan hanya tab lain yang tersambung**, dan foldernya dari panel tab itu. Webview hanya mengirim nomor tab dan path;
   koneksinya dipilih Rust. Di server yang sama (alamat sama), salinan ke tempatnya sendiri dan folder ke dalam dirinya
   sendiri ditolak sebelum apa pun dibuat.
5. **Transfer terdaftar di tab sumber**, tempat user memintanya, memakai giliran transfer tab tujuan, dan berhenti kalau
   salah satu tab ditutup. Pembatalan tetap menunggu file sementara di tujuan terhapus.
6. **Symlink mengikuti aturan unduh**: yang dipilih langsung diikuti; di dalam folder, symlink ke folder dilewati, dan
   lewat FTP semua symlink dilewati karena tujuannya tidak terlihat.

## Konsekuensi

- (+) Memindahkan file antar-server tidak meninggalkan salinan di PC dan tidak butuh ruang disk lokal.
- (+) Tidak ada jalur tulis baru: perlindungan upload (atomic, konflik, mode, pemilik di SFTP) ikut berlaku.
- (−) Kecepatannya dibatasi koneksi yang paling lambat, dan isi file tetap lewat PC (bukan server ke server langsung).
- (−) Lewat FTP berlaku batasan ADR 0018: pemilik tidak diperiksa, dan mode hanya dipasang kalau server mendukung
  `SITE CHMOD`.
