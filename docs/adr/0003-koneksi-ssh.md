# ADR 0003: Koneksi SSH dengan russh, dan dialog native untuk secret

- Status: Diterima
- Tanggal: 2026-12-07

## Konteks

Fase 0 bagian B menguji apakah `russh` 0.66 cukup untuk menggantikan Apache MINA, dan bagaimana password diterima tanpa
melewati webview (D3 di plan).

## Keputusan

1. **`known_hosts` diperiksa kode sendiri.** Pemeriksa bawaan `russh` menganggap file yang gagal dibaca sebagai kosong, dan
   key dengan algoritma lain sebagai host baru. Di TermUL keduanya menghentikan koneksi. Key `@revoked` juga selalu
   ditolak; versi Java hanya mengabaikan entry itu.
2. **Algoritma host key yang sudah tercatat ditawarkan lebih dulu**, supaya server dengan beberapa host key tidak salah
   dianggap berubah.
3. **Host baru disambung dua kali.** Koneksi pertama ditutup selama user membaca fingerprint, lalu koneksi kedua harus
   mengirim key yang sama. Dengan begitu batas waktu server tidak berjalan selama user membaca.
4. **Metode `password` didahulukan daripada `keyboard-interactive`**, karena `russh` meng-zero yang pertama saja. Versi
   Java tidak membedakannya.
5. **Jump host memakai channel di dalam koneksi SSH**, bukan port lokal seperti versi Java. Program lain di PC tidak bisa
   menumpang.
6. **Secret diminta lewat dialog Win32 sendiri** dengan satu kolom password, dan konfirmasi host key lewat message box
   dengan jawaban default "tidak". Dialog kredensial bawaan Windows tidak dipakai karena selalu meminta username.
   Hanya satu dialog yang tampil pada satu waktu.

## Konsekuensi

- (+) Password login dan passphrase tidak pernah masuk webview atau IPC.
- (−) Salinan sementara tetap ada di luar kendali kita: jawaban `keyboard-interactive` di `russh`, buffer paket sebelum
  dienkripsi, dan isi key saat di-decode. Sama jenisnya dengan batasan MINA di versi Java.
- (−) Satu channel yang tidak dibaca menahan **seluruh** koneksi, karena `russh` berhenti membaca socket. Sekarang setiap
  tab punya koneksi sendiri. Sebelum koneksi dipakai bersama (M3), ini harus diselesaikan.
- (−) Pertanyaan server selain password, misalnya kode OTP yang terlihat saat diketik, belum didukung.
- Versi `russh` dikunci dan hanya dinaikkan setelah integration test lolos.
