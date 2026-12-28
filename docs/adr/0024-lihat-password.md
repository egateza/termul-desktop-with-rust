# ADR 0024: Memperlihatkan password di dialog native

- Status: Diterima
- Tanggal: 2026-12-28
- Terkait: ADR 0003 (dialog secret native), ADR 0008 (warna dialog native)

## Konteks

User ingin memeriksa password yang diketik sebelum mengirim atau menyimpannya. Salah ketik baru ketahuan setelah server
menolak login, atau setelah password yang salah tersimpan di vault.

## Keputusan

1. **Kolom di dialog secret punya tombol mata**, yang berubah menjadi mata dicoret selama isinya terlihat. Berlaku untuk
   semua secret yang diketik: login, sudo, root, passphrase, dan master password. Ikonnya `show` dan `hide` dari paket
   ikon yang dipilih user (Line atau Flat), digambar ulang sebagai vektor lewat GDI+ karena dialog ini tanpa webview.
2. **Selalu tersembunyi saat dialog dibuka.** Pilihan terakhir tidak diingat.
3. **Hanya untuk yang sedang diketik.** Password yang sudah tersimpan di vault tetap tidak bisa dilihat.
4. Isinya tetap hanya ada di kontrol native; tidak ada yang melewati webview.

## Konsekuensi

- (+) Salah ketik terlihat sebelum password dikirim.
- (−) Selama terlihat, password bisa terbaca orang di dekat layar atau ikut terekam saat berbagi layar, bisa disalin ke
  clipboard, dan Windows tidak lagi mencegah program lain membaca isi kolomnya.
- (−) Belum ada di macOS: `NSSecureTextField` tidak bisa memperlihatkan isinya.
