# Membuat tema

Satu tema adalah satu file JSON yang mengatur warna aplikasi, warna terminal, dan bentuk komponen (tab, tombol, kolom).

1. Pilih tema yang paling mendekati, lalu klik **Salin tema**. Lokasi filenya muncul di bagian bawah window.
2. Buka file itu di editor, ubah warnanya, lalu simpan. Tampilan ikut berubah dalam sekitar satu detik.

Kalau ada isi yang salah, pesannya muncul di bagian bawah window dan tampilan terakhir yang benar tetap dipakai.

File tema ada di `%APPDATA%\TermUL-Rust\themes`. Tema dari versi Java (`%APPDATA%\TermUL\themes`) bisa disalin ke sana
tanpa diubah, tetapi gambar latarnya belum didukung.

## Contoh

```json
{
  "id": "laut-malam",
  "name": "Laut Malam",
  "base": "dark",
  "ui": {
    "accent": "#4B9EFF",
    "background": "#16181D",
    "foreground": "#E6E6E6",
    "selection": "#264F78",
    "border": "#30343D",
    "radius": 6
  },
  "style": { "preset": "termul" },
  "terminal": {
    "background": "#0C0E12",
    "foreground": "#E6E6E6",
    "selection": "#264F78",
    "cursor": "#E6E6E6",
    "ansi": [
      "#000000", "#CD3131", "#0DBC79", "#E5E510", "#2472C8", "#BC3FBC", "#11A8CD", "#E5E5E5",
      "#666666", "#F14C4C", "#23D18B", "#F5F543", "#3B8EEA", "#D670D6", "#29B8DB", "#FFFFFF"
    ]
  }
}
```

## Isi file

Semua warna memakai format `#RRGGBB`.

| Field | Wajib | Arti |
|---|---|---|
| `id` | Ya | Harus sama dengan nama file. Huruf kecil, angka, dan tanda hubung, paling panjang 40 karakter |
| `name` | Ya | Nama di daftar tema |
| `base` | | `dark` (default) atau `light`. Menentukan warna `ui` yang tidak diisi |
| `ui.accent` | | Slider, fokus, dan tepi tombol saat disorot |
| `ui.background`, `ui.foreground` | | Latar dan teks aplikasi |
| `ui.selection` | | Tab yang aktif |
| `ui.border` | | Garis pembatas dan tepi tombol |
| `ui.surface` | | Latar kolom input. Default-nya sama dengan `ui.background` |
| `ui.secondary` | | Tombol biasa, untuk gaya tombol `solid` dan `soft` |
| `ui.danger` | | Tombol berbahaya dan pesan error |
| `ui.radius` | | Kelengkungan sudut, 0–16 piksel. Default-nya mengikuti `style.preset` |
| `style` | | Bentuk komponen, lihat di bawah |
| `terminal.background`, `terminal.foreground` | Ya | Latar dan teks terminal |
| `terminal.selection` | Ya | Latar teks yang diseleksi |
| `terminal.cursor` | | Warna kursor. Default-nya sama dengan `terminal.foreground` |
| `terminal.ansi` | Ya | Tepat 16 warna: hitam, merah, hijau, kuning, biru, magenta, cyan, putih, lalu versi terangnya |

Warna teks di atas tombol dan tab aktif dipilih otomatis supaya tetap terbaca.

## Bentuk komponen

Cara termudah adalah memilih satu `preset`. Contoh ini memakai warna tema Anda dengan bentuk IBM Carbon:

```json
"style": { "preset": "carbon" }
```

| Preset | Ciri |
|---|---|
| `termul` | Tab berbentuk pil, tombol bergaris tepi. Dipakai kalau `style` tidak diisi |
| `bootstrap` | Tab seperti map, tombol berwarna penuh, sudut membulat |
| `carbon` | Sudut tegas, tab dan kolom bergaris bawah, komponen tinggi, font IBM Plex Sans |
| `neobrutalism` | Garis tebal, bayangan keras, huruf tebal |

Setiap bagian bisa diganti sendiri, misalnya `{ "preset": "carbon", "density": "compact" }`:

| Field | Pilihan |
|---|---|
| `tabs` | `pill`, `underline`, `folder`, `block` |
| `buttons` | `outline`, `solid`, `soft` |
| `fields` | `box`, `underline` |
| `density` | `compact`, `normal`, `spacious` |
| `shadow` | `none`, `soft`, `hard` |
| `borderWidth` | 0–4 piksel. Mulai 2, garisnya juga tampil di tombol `solid` |
| `weight` | `normal`, `medium`, `bold` |
| `font` | Nama satu font yang terpasang di PC. Tidak mengubah font terminal, dan kalah dari font window yang dipilih di Pengaturan |

Tema dengan `id` yang sama dengan tema bawaan akan menggantikannya. Hapus filenya untuk mengembalikan tema bawaan.

## Untuk pengembang

Komponen UI hanya memakai variabel CSS di `apps/desktop/src/styles.css`, tidak pernah warna langsung. Pengecualiannya
warna yang artinya tetap di semua tema, seperti merah tombol tutup. Field baru ditambahkan di
`crates/termul-core/src/theme.rs` sebagai field opsional, supaya tema lama tetap terbaca. Nilai setiap preset ada di
`apps/desktop/src/theme.ts`.

Tombol baru memakai class `button` (ditambah `primary` atau `danger`), dan kolom pilihan memakai `field`. Dengan begitu
komponen baru mengikuti semua gaya. Alasan tema tidak menerima CSS bebas ada di `docs/adr/0002-tema-tanpa-css.md`.
