# ADR 0010: Memeriksa update lewat GitHub Releases

- Status: Diterima
- Tanggal: 2026-12-08

## Konteks

User ingin tahu kalau ada versi baru dan apa isinya, seperti di versi Java. Update hanya boleh dipasang kalau tanda
tangannya valid, sedangkan rilis repo ini belum bertanda tangan (Fase 3).

## Keputusan

1. **Aplikasi hanya memberi tahu.** Tidak ada yang diunduh atau dipasang. Tombolnya membuka halaman rilis di browser, dan
   user memasang installer sendiri.
2. **Permintaan ke GitHub dibuat Rust, bukan webview.** CSP tetap tanpa konten remote. Alamat API dan halaman rilis tetap
   di kode; UI hanya mengirim nomor versi, yang diperiksa sebagai semver. Yang dikirim hanya User-Agent `TermUL`.
3. **HTTP memakai `ureq` dengan TLS bawaan OS.** Kecil, tanpa `unsafe` di kode kita, mengikuti proxy dan sertifikat
   Windows, dan jalan juga di macOS. Hanya HTTPS, dengan batas waktu 15 detik dan batas ukuran jawaban 4 MB.
4. **Versi dibandingkan sebagai semver,** jadi versi lama tidak pernah ditawarkan. Rilis uji hanya ditawarkan ke pemakai
   rilis uji, atau kalau versi yang berjalan tidak ada di daftar, misalnya karena rilisnya ditarik.
5. **Pemeriksaan otomatis berjalan 20 detik setelah start lalu setiap 12 jam,** aktif sejak awal seperti versi Java, dan
   bisa dimatikan di Pengaturan → Tentang. Kalau gagal, misalnya offline, cukup masuk log.
6. **"Yang baru" memakai `docs/release-notes` yang ikut dibundel,** jadi bisa dibaca tanpa internet. Catatan rilis dari
   GitHub dan dari bundel digambar sebagai teks oleh React, tidak pernah sebagai HTML, dan link-nya tidak bisa diklik.

## Konsekuensi

- (+) Tidak ada jalur baru untuk menjalankan kode dari jaringan.
- (−) Keaslian installer masih bergantung pada akun GitHub dan HTTPS sampai rilisnya bertanda tangan.
- (−) GitHub melihat alamat IP user saat pemeriksaan.
- (−) Versi 0.1.0 belum punya fitur ini, jadi pemakainya harus memasang versi berikutnya sendiri.
