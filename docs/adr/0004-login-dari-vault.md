# ADR 0004: Impor vault dan login dari vault

- Status: Diterima
- Tanggal: 2026-12-08

## Konteks

User ingin memakai password yang sudah tersimpan di versi Java. Formatnya sudah bisa dibaca, tetapi belum bisa ditulis.

## Keputusan

1. **`vault.bin` disalin apa adanya**, tanpa dibuka. Master password-nya tetap sama, dan file versi Java hanya dibaca.
   Kalau aplikasi ini sudah punya vault yang berbeda, penggantiannya dikonfirmasi lewat dialog native.
2. **`vault.bin.dpapi` tidak ikut**, jadi "Ingat di PC ini" tidak terbawa.
3. **Secret dicari dengan id profil** dan hanya dipakai di percobaan pertama, sama seperti versi Java. Yang ditolak server
   tidak dikirim lagi; user mengisi sendiri.
4. **Master password ditanyakan sampai benar atau dibatalkan.** Versi Java berhenti setelah 3 kali lalu menampilkan dialog
   password SSH. Dialog itu mudah dikira dialog yang sama, sehingga master password bisa terkirim ke server.
5. **Vault terkunci sendiri setelah 15 menit tidak dipakai**, sama seperti versi Java. Sambungan yang sudah terbuka tidak
   terputus.

## Konsekuensi

- (+) Password login, passphrase, dan master password tidak melewati webview atau IPC.
- (−) Master password perlu diketik lagi setelah aplikasi dibuka ulang atau vault terkunci.
- (−) Password belum bisa ditambah atau diubah dari versi ini. Untuk sementara ubah di versi Java, lalu impor lagi.
- (−) Alamat host yang diubah tetap memakai password yang tersimpan untuk profil itu. Pengamannya verifikasi host key:
  server yang belum dikenal harus disetujui user dulu.
