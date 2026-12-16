# Menerbitkan rilis

Rilis dibuat dari PC Windows dengan `tools/release.ps1`, lalu diunggah ke
[GitHub Releases](https://github.com/egateza/termul-desktop-with-rust/releases).

## Kebutuhan

PowerShell 7 (`pwsh`), Rust, Node 24, dan GitHub CLI yang sudah login (`gh auth status`).

Juga kunci update (ADR 0015), di `~/.tauri/termul-rust.key` atau di path yang ditunjuk `TERMUL_UPDATE_KEY`.

## Kunci update

Installer ditandatangani supaya aplikasi bisa memasang update sendiri. Kunci dibuat sekali, di `apps/desktop`:

```powershell
npx tauri signer generate -w "$HOME\.tauri\termul-rust.key"
```

Perintah ini menanyakan password, lalu membuat `termul-rust.key` (privat) dan `termul-rust.key.pub` (publik). Isi file
`.pub` disalin ke `plugins.updater.pubkey` di `apps/desktop/src-tauri/tauri.conf.json`, lalu di-commit.

- Kunci privat dan password-nya tidak pernah masuk repo, CI, atau chat. Simpan cadangannya di password manager.
- Kalau kunci atau password-nya hilang, update dari aplikasi berhenti bekerja. Pemakai harus memasang versi berikutnya
  secara manual, dengan kunci baru di dalamnya. Kunci yang bocor diganti dengan cara yang sama.
- `release.ps1` menanyakan password-nya, kecuali `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` sudah diisi. Skrip juga menolak
  menandatangani kalau kunci publik di `tauri.conf.json` bukan pasangannya.

## Langkah

1. Naikkan `version` di `[workspace.package]` dalam `Cargo.toml`, lalu jalankan `cargo check` supaya `Cargo.lock` ikut
   berubah. Nomor yang sudah dirilis tidak dipakai lagi.
2. Tulis catatan rilis untuk pengguna di `docs/release-notes/v<versi>.md`. Isinya juga tampil di aplikasi ("Yang baru"),
   yang hanya mengenal judul, daftar satu tingkat, paragraf, blok kode, tebal, dan `kode`; link tampil sebagai teks.
   Bagian "Memasang" menjelaskan Windows dan macOS; salin dari catatan rilis sebelumnya.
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

## macOS

Setelah rilis terbit, workflow `.github/workflows/macos.yml` membangun `.dmg` universal (Apple Silicon dan Intel) dari
tag itu dan mengunggahnya ke rilis yang sama, biasanya 20 sampai 30 menit kemudian. Tidak ada langkah tambahan. Kalau
build-nya gagal, rilis Windows tetap terbit; jalankan ulang job-nya di tab Actions.

- Build-nya juga bisa dijalankan manual dari tab Actions (**Run workflow**). Hasilnya hanya artifact untuk dicoba.
- Aplikasinya ditandatangani ad-hoc, bukan dengan sertifikat Apple, jadi macOS memperingatkan saat pertama dibuka.
  Catatan rilis menjelaskan cara membukanya.
- Tidak ada tanda tangan update, karena kunci update tidak pernah masuk CI. Pemakai macOS memasang versi baru secara
  manual (ADR 0021).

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
| `TermUL-Rust_<versi>_universal.dmg` | Aplikasi macOS, diunggah workflow macOS |
| `SHA256SUMS-macos.txt` | Hash file `.dmg` |

Untuk update dari aplikasi juga ada:

| File | Isi |
|---|---|
| `TermUL-Rust_<versi>_x64-setup.exe.sig` | Tanda tangan installer, terikat ke nomor versinya |
| `latest.json` | Versi, tanda tangan, dan alamat installer; dibaca aplikasi saat user menekan Perbarui |

Installer belum bertanda tangan Authenticode, jadi SmartScreen tetap bisa memperingatkan saat pemasangan manual.
`SHA256SUMS.txt` hanya membuktikan unduhannya utuh, bukan siapa pembuatnya; update dari aplikasi memeriksa `.sig`.

## Menguji update tanpa menerbitkan

Build uji `--features uji-update` membaca daftar rilis, `latest.json`, dan installer dari server lokal yang ditunjuk
`TERMUL_UJI_UPDATE` (misalnya `http://127.0.0.1:8765`), dan boleh memakai kunci publik uji lewat `--config`. Pakai
`productName` dan `identifier` lain supaya tidak menimpa TermUL yang terpasang. Tanda tangan tetap diperiksa.

## Menarik rilis yang bermasalah

```powershell
gh release delete v<versi> --cleanup-tag
```

Yang sudah mengunduh tetap memilikinya, jadi terbitkan perbaikannya dengan nomor yang lebih tinggi.
