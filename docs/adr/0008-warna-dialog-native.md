# ADR 0008: Warna dialog native

- Status: Diterima
- Tanggal: 2026-12-08

## Konteks

Dialog password dan pertanyaan berisiko (host baru, ganti vault, hapus password) sengaja native, supaya secret tidak
lewat webview. Sebelumnya dialog itu memakai kontrol bawaan Windows dengan warna tetap, jadi tampilannya berbeda dari
aplikasi. Supaya mengikuti tema, warnanya harus datang dari UI, padahal dialog ini juga dipakai untuk peringatan keamanan.

## Keputusan

1. **Dialog tetap native dan digambar sendiri di `termul-platform`.** Kolom dan tombol digambar dengan GDI, dan judul window
   diberi warna lewat DWM. Secret tetap hanya ada di kontrol edit dan Rust.
2. **UI hanya mengirim warna, lewat command `dialog_colors`.** Isinya tujuh warna `#RRGGBB`, mode gelap/terang, dan radius.
   Field lain ditolak. Teks dialog, tombol, dan jawabannya tetap ditentukan Rust.
3. **Palet yang sulit dibaca diganti palet bawaan.** Kontras teks terhadap latar dan kolom minimal 4,5:1, dan teks tombol
   utama terhadap aksennya minimal 3:1. Radius dibatasi 12 px. Jadi webview yang disusupi pun tidak bisa menyembunyikan
   isi peringatan, misalnya dengan teks yang warnanya sama dengan latar.
4. **Pertanyaan berisiko tetap bawaannya "Tidak".** Tombol "Tidak" difokus dan menjadi default (Enter), Escape dan tombol
   tutup berarti "Tidak", dan tombol "Ya" bergaris warna bahaya.

## Konsekuensi

- (+) Dialog terlihat menyatu dengan tema, termasuk judul window di Windows 11.
- (+) Aturan keamanan dialog tidak bergantung pada webview.
- (−) Dialog tidak lagi memakai MessageBox, jadi ikon peringatan Windows tidak tampil. Bunyi peringatannya tetap ada.
- (−) Tombol digambar sendiri dan belum punya efek hover.
