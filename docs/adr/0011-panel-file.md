# ADR 0011: Panel file lewat SFTP

- Status: Diterima
- Tanggal: 2026-12-08

## Konteks

Fase 2 menambahkan SFTP. Tahap pertamanya hanya melihat isi folder dan mengunduh, jadi belum ada yang ditulis ke server.
Nama, ukuran, dan isi file datang dari server yang tidak dipercaya, sedangkan hasilnya ditulis ke disk user.

## Keputusan

1. **SFTP memakai koneksi SSH tab itu.** Tidak ada login kedua, dan host key-nya sudah diverifikasi. Melihat folder dan
   mengunduh memakai channel terpisah. Kalau server membatasi jumlah channel, unduhan memakai channel yang sudah ada.
2. **Protokolnya dari `russh-sftp`** (Apache-2.0), dibungkus `termul-sftp`. Versinya dikunci, sama seperti `russh`.
3. **Folder lokal hanya dari dialog native.** Webview menyebut path di server, tidak pernah path lokal. Konfirmasi
   menimpa juga dialog native. Jadi webview tidak bisa menulis ke lokasi pilihannya sendiri.
4. **Nama dari server diperiksa sebelum dipakai di disk.** Nama yang bisa keluar dari folder tujuan, berisi `:`, atau
   berarti device di Windows (`NUL`, `COM1`) tidak diunduh. Di dalam folder, symlink ke folder dilewati karena bisa
   berputar. Yang dilewati selalu disebutkan ke user.
5. **Unduhan ditulis ke file `.termul-*.part` lalu di-rename.** File lama tetap utuh kalau unduhan gagal, dibatalkan, atau
   koneksinya putus. Tanpa persetujuan user, file yang muncul di tengah jalan pun tidak ditimpa.
6. **Satu unduhan pada satu waktu per tab,** yang lain mengantre. Jumlah isi folder, kedalaman, dan data yang diminta
   sekaligus dibatasi.
7. **Log mencatat path, ukuran, dan lama unduhan, tidak pernah isinya.** Karakter kontrol di nama file diganti `?`, supaya
   nama file tidak bisa memalsukan baris log.

## Konsekuensi

- (+) Terminal tetap responsif selama mengunduh, dan menutup tab menghentikan semuanya.
- (−) Keluar dari shell menutup koneksi, jadi unduhan di tab itu ikut berhenti. Unduhan belum bisa dilanjutkan.
- (−) Server dengan `MaxSessions 1` tidak bisa memakai panel file, karena channel-nya sudah dipakai terminal.
- (−) File dengan nama yang bukan UTF-8 tampil, tetapi hanya bisa diunduh bersama foldernya.
- (−) Waktu ubah dan izin file tidak ikut disalin ke PC.
