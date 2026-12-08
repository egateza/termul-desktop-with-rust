# ADR 0011: Panel file lewat SFTP

- Status: Diterima
- Tanggal: 2026-12-08

## Konteks

Fase 2 menambahkan SFTP. Nama, ukuran, dan isi file datang dari server yang tidak dipercaya, sedangkan unduhan ditulis ke
disk user. Upload, ganti nama, ubah izin, dan hapus mengubah server produksi, jadi kesalahan di sana sulit dikembalikan.

## Keputusan

1. **SFTP memakai koneksi SSH tab itu.** Tidak ada login kedua, dan host key-nya sudah diverifikasi. Melihat folder dan
   mengunduh memakai channel terpisah. Kalau server membatasi jumlah channel, unduhan memakai channel yang sudah ada.
2. **Protokolnya dari `russh-sftp`** (Apache-2.0), dibungkus `termul-sftp`. Versinya dikunci, sama seperti `russh`.
3. **Path lokal hanya dari user.** Webview menyebut path di server, tidak pernah path lokal. File dan folder lokal dipilih
   di dialog native atau dijatuhkan ke window. Path yang dijatuhkan disimpan di Rust, dan webview hanya menerima nomor yang
   berlaku sekali. Menimpa dan menghapus dikonfirmasi di dialog native yang menyebut server dan path-nya.
4. **Nama dari server diperiksa sebelum dipakai di disk.** Nama yang bisa keluar dari folder tujuan, berisi `:`, atau
   berarti device di Windows (`NUL`, `COM1`) tidak diunduh. Di dalam folder, symlink ke folder dilewati karena bisa
   berputar. Yang dilewati selalu disebutkan ke user.
5. **Unduhan ditulis ke file `.termul-*.part` lalu di-rename.** File lama tetap utuh kalau unduhan gagal, dibatalkan, atau
   koneksinya putus. Tanpa persetujuan user, file yang muncul di tengah jalan pun tidak ditimpa.
6. **Satu transfer pada satu waktu per tab,** yang lain mengantre. Jumlah isi folder, kedalaman, dan data yang diminta
   sekaligus dibatasi.
7. **Log mencatat path, ukuran, dan lama transfer, juga setiap perubahan di server, tetapi tidak pernah isi file.** Karakter kontrol di nama file diganti `?`, supaya
   nama file tidak bisa memalsukan baris log.
8. **Upload ditulis ke `.termul-*.tmp` di folder tujuan lalu di-rename** dengan `posix-rename@openssh.com`. Mode dan grup
   file lama dipasang dulu, dan kalau tujuannya symlink, yang diganti file aslinya. Di server tanpa ekstensi itu, file lama
   disisihkan sampai penggantinya terpasang, bukan dihapus dulu seperti di versi Java.
9. **File yang tidak bisa ditulis user, atau yang pemilik atau grupnya akan berubah, tidak ditimpa.** Rename hanya butuh izin
   di foldernya, jadi tanpa pemeriksaan ini file milik root bisa berganti pemilik. File seperti itu menunggu "Edit sebagai
   root" di Fase 3.
10. **Di folder lokal, symlink dan junction tidak diunggah,** karena bisa menunjuk file di luar folder yang dipilih.
11. **Hapus tidak pernah mengikuti symlink,** menolak `/` dan path yang tidak jelas, dan berhenti di kegagalan pertama.
    Ganti nama dan folder baru tidak pernah menimpa.
12. **Path yang berisi karakter tak terlihat tidak disalin ke clipboard.** Baris baru di nama file akan menjalankan sisanya
    saat ditempel di terminal.

## Konsekuensi

- (+) Terminal tetap responsif selama transfer, dan menutup tab menghentikan semuanya.
- (−) Keluar dari shell menutup koneksi, jadi transfer di tab itu ikut berhenti. Transfer belum bisa dilanjutkan.
- (−) Server dengan `MaxSessions 1` tidak bisa memakai panel file, karena channel-nya sudah dipakai terminal.
- (−) File dengan nama yang bukan UTF-8 tampil, tetapi hanya bisa diunduh atau dihapus bersama foldernya.
- (−) Waktu ubah file tidak ikut disalin, dan izin file tidak ikut ke PC. File baru di server memakai izin bawaan server.
- (−) Menimpa berarti mengganti file, jadi hard link terputus, dan ACL atau atribut khususnya hilang.
- (−) Kalau koneksi putus mendadak di tengah upload, satu file `.termul-*.tmp` bisa tertinggal di server.
