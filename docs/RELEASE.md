# Menerbitkan rilis

Rilis dibuat dari PC Windows dengan `tools/release.ps1`, lalu diunggah ke
[GitHub Releases](https://github.com/egateza/termul-desktop-with-rust/releases).

## Kebutuhan

PowerShell 7 (`pwsh`), Rust, Node 24, dan GitHub CLI yang sudah login (`gh auth status`).

## Langkah

1. Naikkan `version` di `[workspace.package]` dalam `Cargo.toml`, lalu jalankan `cargo check` supaya `Cargo.lock` ikut
   berubah. Nomor yang sudah dirilis tidak dipakai lagi.
2. Tulis catatan rilis untuk pengguna di `docs/release-notes/v<versi>.md`. Isinya juga tampil di aplikasi ("Yang baru"),
   yang hanya mengenal judul, daftar satu tingkat, paragraf, blok kode, tebal, dan `kode`; link tampil sebagai teks.
3. Coba build tanpa menerbitkan:
   ```powershell
   pwsh tools/release.ps1 -DryRun
   ```
   Hasilnya ada di `target/rilis/aset`. Pasang installer-nya dan coba aplikasinya.
4. Commit, push ke `main`, dan tunggu CI lolos.
5. Terbitkan:
   ```powershell
   pwsh tools/release.ps1
   ```

| Opsi | Fungsi |
|---|---|
| `-DryRun` | Build dan periksa saja. Boleh dari kode yang belum di-commit |
| `-Prerelease` | Rilis uji: ditandai *Pre-release*, tidak menjadi *Latest*, dan tidak ditawarkan ke pemakai rilis biasa |
| `-Draft` | Belum terlihat orang lain sampai **Publish release** diklik di GitHub |

## Yang diperiksa script

Rilis dibatalkan kalau:

- ada perubahan yang belum di-commit, atau `HEAD` berbeda dari `origin/main`;
- CI untuk commit itu belum lolos;
- tag atau rilis untuk versi itu sudah ada, atau catatan rilisnya belum ditulis;
- exe memuat path PC pembuatnya. Pesan panic Rust biasanya membawa path seperti `C:\Users\<nama>\.cargo`, jadi script
  menggantinya saat build lalu memeriksa hasilnya.

## Aset

| File | Isi |
|---|---|
| `TermUL-Rust_<versi>_x64-setup.exe` | Installer Windows |
| `THIRD-PARTY-LICENSES.txt` | Lisensi semua komponen di dalam aplikasi; juga ikut terpasang |
| `SHA256SUMS.txt` | Hash kedua file di atas |

Installer belum bertanda tangan dan belum ada update otomatis (Fase 3 di [PLAN.md](PLAN.md)). `SHA256SUMS.txt` hanya
membuktikan unduhannya utuh, bukan siapa pembuatnya.

## Menarik rilis yang bermasalah

```powershell
gh release delete v<versi> --cleanup-tag
```

Yang sudah mengunduh tetap memilikinya, jadi terbitkan perbaikannya dengan nomor yang lebih tinggi.
