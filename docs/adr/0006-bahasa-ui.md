# ADR 0006: Bahasa UI

- Status: Diterima
- Tanggal: 2026-12-08

## Keputusan

1. **Teks UI ada di `apps/desktop/src/i18n`, satu file per bahasa, tanpa library.** Teks yang memuat nilai ditulis sebagai
   fungsi, jadi bentuk jamak dan urutan kata mengikuti bahasanya masing-masing.
2. **Bahasa Indonesia (`id.ts`) adalah acuan.** Tipe bahasa lain diturunkan dari situ, sehingga terjemahan yang kurang
   menjadi error TypeScript, bukan teks kosong saat aplikasi berjalan.
3. **Pilihannya disimpan di setting `language`** dan langsung berlaku. Tag yang tidak dikenal memakai Bahasa Indonesia.
4. **Dialog native punya teksnya sendiri di Rust** (`src-tauri/src/texts.rs`), karena dialog itu sengaja tidak
   bergantung pada webview. Strukturnya sama dengan `src/i18n`: satu tabel per bahasa, Bahasa Indonesia acuannya, dan
   kolom yang tidak diisi menjadi error saat build. Bahasanya dibaca dari setting `language` saat aplikasi mulai dan
   setiap pengaturan disimpan. Ini mencakup judul, isi, tombol, dan judul dialog file (2026-12-11).
5. **Pesan error dan log dari Rust belum diterjemahkan.** Rencananya Rust mengirim kode error beserta nilainya dan UI
   yang menyusun kalimatnya. Sampai itu dikerjakan, alasan dari crate lain di dalam dialog, misalnya sebab sertifikat
   FTPS ditolak, juga masih berbahasa Indonesia.

## Konsekuensi

- (+) Menambah bahasa cukup satu file dan satu baris di `i18n/index.ts`.
- (+) Tidak ada dependensi baru dan tidak ada file bahasa yang dimuat saat aplikasi berjalan.
- (−) Semua bahasa ikut di dalam bundle. Untuk beberapa bahasa ukurannya tidak berarti.
- (−) Sampai butir 5 dikerjakan, tampilan berbahasa Inggris masih memunculkan pesan error berbahasa Indonesia.
