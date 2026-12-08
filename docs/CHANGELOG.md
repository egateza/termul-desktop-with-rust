# Perubahan di luar plan

Perubahan yang termasuk plan dicatat di [PLAN.md](PLAN.md).

## 2026-12-08

- **Perbaikan: sesi SSH tertinggal saat tab ditutup ketika server tidak membaca input**, misalnya setelah paste beberapa MB
  ke program yang tidak membacanya. Task tab tertahan di pengiriman input dan tidak melihat tab ditutup. Sekarang penutupan
  punya sinyal sendiri. Diuji lewat aplikasi ke container; belum ada test otomatis di repo untuk keadaan ini.

## 2026-12-07

- **Tema mengatur bentuk komponen, bukan hanya warna.** Bentuk tab, tombol, kolom, kerapatan, bayangan, garis, dan font bisa
  dipilih dari file tema. Ada preset Bootstrap, IBM Carbon, dan Neobrutalism, masing-masing terang dan gelap. Alasannya:
  permintaan user; plan hanya menyebut tema gelap dan terang. Batasannya ada di ADR 0002, panduannya di `TEMA.md`.
- **Tema sendiri lewat file JSON**, dan perubahan filenya langsung terlihat tanpa restart. Formatnya sama dengan versi Java,
  jadi 28 tema versi Java ikut dibawa.
- **Font IBM Plex Sans ikut dibundel** (lisensi OFL) untuk preset Carbon, karena CSP melarang memuat font dari internet.
- **Lisensi ISC diizinkan di `deny.toml`.** Dipakai `ring`, yang dibawa `russh`. Sama permisifnya dengan MIT.
