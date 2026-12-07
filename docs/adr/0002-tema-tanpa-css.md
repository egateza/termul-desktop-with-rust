# ADR 0002: Tema memakai pilihan tertutup, bukan CSS bebas

- Status: Diterima
- Tanggal: 2026-12-07
- Nomor 0001 disediakan untuk hasil Fase 0

## Konteks

User ingin tema mengubah bentuk komponen, bukan hanya warna, misalnya bergaya Bootstrap atau IBM Carbon. Cara paling
bebas adalah mengizinkan CSS di file tema. Namun file tema bisa berasal dari orang lain, sedangkan aplikasi ini
menampilkan konfirmasi host key dan penanda server produksi.

## Keputusan

File tema hanya berisi data: warna `#RRGGBB`, angka yang dibatasi, satu nama font, dan pilihan dari daftar tetap. Semuanya
divalidasi di Rust. CSS-nya ditulis di aplikasi dan dipilih lewat variabel serta atribut `data-*`.

## Konsekuensi

- (+) Tema tidak bisa menyisipkan aturan CSS untuk menyembunyikan peringatan atau memalsukan bagian UI. CSP tetap ketat.
- (+) Pilihan bisa digabung bebas, dan komponen baru otomatis mengikuti semua gaya.
- (−) Gaya di luar daftar perlu ditambahkan di kode aplikasi.
- (−) Tema masih bisa memakai warna yang membuat teks biasa sulit dibaca. Saat konfirmasi host key dan bingkai host
  sensitif dibuat, warnanya tidak boleh bergantung pada tema.
