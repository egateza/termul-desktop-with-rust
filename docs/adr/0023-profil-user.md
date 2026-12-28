# ADR 0023: Profil user yang dipakai bersama beberapa host

- Status: Diterima
- Tanggal: 2026-12-28
- Terkait: ADR 0004 (login dari vault), ADR 0005 (kelola vault), ADR 0020 (Quick connect)

## Konteks

User punya banyak server dengan username dan password yang sama. Sebelumnya keduanya diisi ulang di setiap host, dan
setiap ganti password harus diubah satu per satu. Versi Java tidak punya fitur ini.

## Keputusan

1. **Profil user berisi nama dan username**, disimpan di `profiles.json` (`users`). Host menunjuknya lewat `userId`.
2. **Password login dan sudo-nya di vault yang sama**, dengan id profil user. Format vault tidak berubah. Isinya tetap
   hanya diketik di dialog native dan tidak pernah melewati webview.
3. **Password root dan passphrase key tetap milik host**, karena keduanya milik server atau file key, bukan user itu.
4. **Host yang memakai profil user hanya memakai password login dan sudo dari sana.** Password lama milik host tidak
   dijadikan cadangan, supaya tidak ada password yang terkirim tanpa terlihat di form. Password itu tidak dihapus dan
   dipakai lagi kalau profil user dilepas. Pemiliknya ditentukan di satu tempat: `Vault::owner`.
5. **Username host adalah salinan** dari profil user, disamakan setiap kali daftar host dibaca atau profil user diubah.
   Jadi alamat, log, dan perintah `ssh` tidak perlu tahu soal profil user.
6. **Menghapus profil user tidak menghapus host.** Password-nya dihapus dari vault, dan host menyimpan username terakhir.
7. **Ekspor dan impor tidak membawa profil user.** `userId` di file impor dibuang, supaya file dari orang lain tidak bisa
   mengarahkan password yang tersimpan di sini ke servernya.
8. **Quick connect boleh memakai profil user.** Host sementaranya tetap tidak menyimpan secret; ini memperluas ADR 0020
   butir 3.

## Konsekuensi

- (+) Ganti password cukup sekali untuk semua host yang memakainya.
- (−) Satu password untuk banyak server berarti satu server yang dikuasai orang lain bisa membocorkan akses ke yang lain.
  Key SSH tetap pilihan yang lebih aman.
- (−) Setelah impor di komputer lain, profil user harus dibuat dan dipilih ulang.
