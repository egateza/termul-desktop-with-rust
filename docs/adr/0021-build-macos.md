# ADR 0021: Build macOS di GitHub Actions untuk setiap rilis

- Status: Diterima
- Tanggal: 2026-12-16
- Terkait: ADR 0015 (update bertanda tangan), `docs/RELEASE.md`, Fase 4 di `docs/PLAN.md`

## Konteks

Rilis dibuat dari PC Windows dengan `tools/release.ps1`, yang tidak bisa membangun aplikasi macOS. User sudah mencoba
TermUL di Mac dan meminta setiap rilis ke depan juga menyertakan versi macOS, sebelum Fase 4 selesai.

Installer Windows ditandatangani dengan kunci update di PC user, dan aturan di `RELEASE.md` melarang kunci itu masuk CI.
Sertifikat Apple Developer untuk signing dan notarization belum ada.

## Keputusan

1. **`.github/workflows/macos.yml` berjalan saat rilis terbit** (`release: published`, juga untuk pre-release). Workflow
   itu membangun `.dmg` universal (Apple Silicon dan Intel) dari tag rilis, lalu mengunggahnya bersama
   `SHA256SUMS-macos.txt` ke rilis yang sama. Sebelumnya workflow memastikan versi di `Cargo.toml` sama dengan tag, lalu
   menjalankan test, clippy, dan aplikasinya sendiri sebentar.
2. **Hanya job unggah yang bisa menulis ke rilis.** Job build memakai izin baca saja; job unggah terpisah, tanpa
   checkout kode, hanya mengunduh artifact build lalu `gh release upload`.
3. **Kunci update tetap di PC user.** Build macOS tidak membuat tanda tangan update, dan `latest.json` hanya berisi
   Windows. Di macOS, Perbarui tidak bisa memasang update, dan versi baru dipasang manual dari halaman rilis.
4. **Ditandatangani ad-hoc** (`signingIdentity: "-"`), bukan dengan sertifikat Apple. Tanpa tanda tangan sama sekali,
   aplikasi Apple Silicon yang diunduh dianggap rusak. Dengan ad-hoc, macOS memperingatkan dan user membukanya lewat
   **Open Anyway**. Catatan rilis menjelaskan caranya.
5. **Lisensi komponen ikut di dalam aplikasi**, sama dengan installer Windows. Pengumpulnya dipindah ke
   `tools/third-party-licenses.ps1`, yang dipakai bersama `release.ps1` dan workflow macOS.

## Konsekuensi

- (+) Setiap rilis punya versi macOS tanpa langkah tambahan dari PC Windows.
- (+) Kunci update tidak pernah keluar dari PC user.
- (−) Pemakai macOS tidak mendapat update dari aplikasi dan harus melewati peringatan Gatekeeper.
- (−) `.dmg` muncul sekitar 30 menit setelah rilis terbit. Kalau build-nya gagal, rilis tetap terbit tanpa versi macOS.
- (−) Isi `.dmg` hanya bisa dicocokkan dengan hash dari rilis yang sama, bukan dengan tanda tangan pembuatnya.
