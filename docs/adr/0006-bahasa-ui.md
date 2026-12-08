# ADR 0006: Bahasa UI

- Status: Diterima
- Tanggal: 2026-12-08

## Keputusan

1. **Teks UI ada di `apps/desktop/src/i18n`, satu file per bahasa, tanpa library.** Teks yang memuat nilai ditulis sebagai
   fungsi, jadi bentuk jamak dan urutan kata mengikuti bahasanya masing-masing.
2. **Bahasa Indonesia (`id.ts`) adalah acuan.** Tipe bahasa lain diturunkan dari situ, sehingga terjemahan yang kurang
   menjadi error TypeScript, bukan teks kosong saat aplikasi berjalan.
3. **Pilihannya disimpan di setting `language`** dan langsung berlaku. Tag yang tidak dikenal memakai Bahasa Indonesia.
4. **Teks dari Rust belum diterjemahkan**, yaitu pesan error, dialog native, dan log. Rencananya Rust mengirim kode error
   beserta nilainya dan UI yang menyusun kalimatnya. Dialog native perlu teksnya sendiri di Rust, karena dialog itu
   sengaja tidak bergantung pada webview.

## Konsekuensi

- (+) Menambah bahasa cukup satu file dan satu baris di `i18n/index.ts`.
- (+) Tidak ada dependensi baru dan tidak ada file bahasa yang dimuat saat aplikasi berjalan.
- (−) Semua bahasa ikut di dalam bundle. Untuk beberapa bahasa ukurannya tidak berarti.
- (−) Sampai butir 4 dikerjakan, tampilan berbahasa Inggris masih memunculkan pesan berbahasa Indonesia.
