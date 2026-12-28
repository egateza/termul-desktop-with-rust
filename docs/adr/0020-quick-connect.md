# ADR 0020: Quick connect dengan profil sementara

- Status: Diterima; butir 3 diperluas oleh ADR 0023 (profil user)
- Tanggal: 2026-12-16
- Terkait: ADR 0003 (koneksi SSH), ADR 0004 (login dari vault), ADR 0018 (FTP)

## Konteks

User ingin menyambung ke server tanpa menyimpan profilnya: setelah tab ditutup, tidak ada jejak host itu di daftar host.
Versi Java tidak punya fitur ini. Selama tab terbuka, aplikasi tetap butuh profil lengkap (alamat, protokol, jump host,
cara login) untuk menyambung, menyambung ulang, menduplikat tab, dan membuka panel file.

## Keputusan

1. **Profil sementara hanya ada di memori** (`ProfileStore::add_temporary`). Profil itu diperiksa dengan aturan yang sama
   dengan profil tersimpan, tetapi tidak pernah ditulis ke `profiles.json`, tidak masuk daftar host, Favorit, atau
   Terakhir dipakai, dan OS-nya tidak dideteksi. Pencarian untuk menyambung memakai `load_with_temporary`; semua jalur
   yang mengubah profil tetap lewat `ProfileStore::update`, yang tidak pernah melihat profil sementara.
2. **Hilang saat tab terakhirnya ditutup.** `ssh_close` menghapusnya begitu tidak ada tab lain dengan host itu. Menutup
   aplikasi juga menghapusnya karena tidak pernah ada di disk.
3. **Secret tidak masuk vault.** Id profil sementara selalu baru, jadi vault tidak punya secret untuknya dan tidak meminta
   master password. Password ditanyakan lewat dialog native setiap kali menyambung. `secret_store` menolak profil
   sementara, jadi tidak ada secret yang tertinggal setelah profilnya hilang.
4. **Host key dan sertifikat FTPS tetap diingat** di `known_hosts` dan daftar sertifikat FTPS, dengan TOFU yang sama.
   Melupakannya membuat key yang berubah tidak terdeteksi pada sambungan berikutnya, jadi aturan keamanan nomor 4 tetap
   berlaku tanpa pengecualian. Keputusan ini dipilih user.
5. **FTP tanpa enkripsi dikonfirmasi lewat dialog native setiap kali**, karena tidak ada profil tersimpan yang mencatat
   persetujuan sebelumnya.
6. **Dibuka dari tombol Tambah** di panel host, yang kini menawarkan "Profil baru" atau "Quick connect". Quick connect
   memakai dialog sendiri dan tidak membuka Kelola host. Isian koneksinya memakai komponen yang sama dengan form host
   (`ConnectionFields`). Nama profil diambil dari alamatnya (`user@host:port`).

## Konsekuensi

- (+) Server sekali pakai tidak mengotori daftar host atau vault.
- (+) Tidak ada jalur sambung baru: verifikasi host key, jump host, dan login sama dengan host tersimpan.
- (−) Bookmark khusus host itu tidak disimpan, karena daftar bookmark dirapikan dari profil tersimpan.
- (−) Catatan edit yang belum terunggah untuk host itu tetap ada di disk setelah tab ditutup, tetapi tidak bisa diunggah
  lagi karena profilnya sudah hilang.
- (−) Password harus diketik ulang setiap kali menyambung, termasuk saat menyambung ulang.
