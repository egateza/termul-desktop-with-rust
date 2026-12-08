# TermUL versi Rust

SSH client desktop untuk Windows, dibuat dengan Rust dan Tauri 2. Repo ini menulis ulang
[TermUL versi Java](https://github.com/egateza/TermUL).

> **Masih tahap uji.** Aplikasi ini memegang password server dan belum melewati masa uji pakai. Untuk pekerjaan
> sehari-hari, pakai dulu versi Java.

## Fitur

- SSH dengan key, password, keyboard-interactive, dan jump host
- Host baru dikonfirmasi lewat fingerprint; host key yang berubah ditolak, dan yang tersimpan bisa dilihat dan dihapus
- Vault terenkripsi untuk password login, sudo, root, dan passphrase key, yang tidak pernah melewati webview
- Panel file lewat SFTP: unduh, unggah, ganti nama, ubah izin, dan hapus, di samping terminal
- Edit file server di editor PC, dengan upload setiap kali disimpan dan peringatan kalau file-nya berubah di server; gambar
  dan dokumen bisa dilihat saja; bookmark folder
- Pengelola host, tes koneksi, impor dari versi Java, dan ekspor
- Tema, font, shortcut yang bisa diganti, dan gambar latar terminal
- Pemberitahuan versi baru dari GitHub Releases (bisa dimatikan); pemasangannya tetap manual

Edit file remote dan terminal lokal belum ada. Rencananya di [docs/PLAN.md](docs/PLAN.md).

## Memasang

Unduh installer dari [Releases](https://github.com/egateza/termul-desktop-with-rust/releases). Installer belum bertanda
tangan, jadi Windows SmartScreen bisa menampilkan peringatan.

## Menjalankan dari kode

Butuh Rust (toolchain MSVC), Visual Studio Build Tools, dan Node 24.

```powershell
cd apps/desktop
npm ci
npm run tauri dev
```

Test: `cargo test --workspace`, dan `npm test` di `apps/desktop`. Test SSH butuh Docker:
`cargo test -p termul-ssh --test openssh -- --ignored`.

## Dokumen

- [Plan](docs/PLAN.md), [perubahan di luar plan](docs/CHANGELOG.md), dan [keputusan arsitektur](docs/adr)
- [Membuat tema](docs/TEMA.md)
- [Menerbitkan rilis](docs/RELEASE.md)

## Lisensi

[MIT](LICENSE)
