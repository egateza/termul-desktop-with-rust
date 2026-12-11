import type { IDisposable, ITheme, Terminal } from "@xterm/xterm";

/**
 * Pencarian di daftar: setiap kata di `query` harus ada di salah satu `fields`, tanpa membedakan huruf besar/kecil.
 * Query kosong cocok dengan semuanya.
 */
export function matchesWords(fields: readonly string[], query: string): boolean {
  const text = fields.join("\n").toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .every((word) => text.includes(word));
}

/** Hasil pencarian di terminal. `index` mulai dari 0, dan -1 kalau jumlahnya melewati batas sorotan xterm. */
export interface SearchResults {
  index: number;
  count: number;
}

/** Posisi hasil pencarian yang aktif di buffer: kolom, baris, dan panjangnya dalam sel. */
export interface SearchCursor {
  col: number;
  row: number;
  length: number;
}

type Selectable = Pick<Terminal, "cols" | "hasSelection" | "select" | "getSelectionPosition" | "clearSelection">;

/**
 * Menjalankan `find` dari addon pencarian xterm tanpa meninggalkan seleksi. Addon itu memilih (select) hasil yang
 * aktif, dan memakai seleksi tersebut sebagai titik mulai pencarian berikutnya. Seleksi membuat klik kanan dan Ctrl+C
 * menyalin teks, jadi seleksinya hanya dipasang selama `find` berjalan; posisinya disimpan di `cursor`, dan hasil
 * aktifnya cukup ditandai sorotan. Seleksi yang dibuat user sendiri tetap menjadi titik mulai, seperti sebelumnya.
 */
export function findWithoutSelection(
  term: Selectable,
  cursor: SearchCursor | null,
  find: () => boolean,
): { found: boolean; cursor: SearchCursor | null } {
  if (cursor && !term.hasSelection()) {
    term.select(cursor.col, cursor.row, cursor.length);
  }
  const found = find();
  const position = term.getSelectionPosition();
  term.clearSelection();
  if (!found || !position) {
    return { found, cursor: null };
  }
  const { start, end } = position;
  return {
    found,
    cursor: { col: start.x, row: start.y, length: (end.y - start.y) * term.cols + end.x - start.x },
  };
}

type Decorating = Pick<Terminal, "cols" | "buffer" | "registerMarker" | "registerDecoration">;

/**
 * Sorotan hasil yang aktif, dibuat sendiri di lapisan atas. Sorotan aktif dari addon kalah oleh sorotan hasil biasa:
 * xterm menaruh decoration baru di depan decoration lama pada baris yang sama, sehingga warna yang lama yang tampil.
 * Hasil yang terlipat ke baris berikutnya diberi satu decoration per baris. Buang hasilnya dengan `dispose()`.
 */
export function markActive(term: Decorating, cursor: SearchCursor, colors: { background: string; border: string }) {
  const { baseY, cursorY } = term.buffer.active;
  const marks: IDisposable[] = [];
  let col = cursor.col;
  let left = cursor.length;
  for (let row = cursor.row; left > 0; row++) {
    const width = Math.min(term.cols - col, left);
    const marker = term.registerMarker(row - baseY - cursorY);
    if (marker) {
      const decoration = term.registerDecoration({
        marker,
        x: col,
        width,
        layer: "top",
        backgroundColor: colors.background,
      });
      if (decoration) {
        // Bingkai lewat CSSOM, bukan atribut style, supaya tidak diblokir CSP.
        decoration.onRender((element) => {
          element.style.outline = `1px solid ${colors.border}`;
        });
        // Marker dibuang setelah decoration-nya, seperti di addon. Kalau marker dibuang lebih dulu, barisnya menjadi -1
        // selagi decoration masih ada di daftar terurut xterm, dan sorotan di baris sekitarnya ikut hilang.
        decoration.onDispose(() => marker.dispose());
        marks.push(decoration);
      } else {
        marker.dispose();
      }
    }
    left -= width;
    col = 0;
  }
  return marks;
}

/** Membuang sorotan dari `markActive`. */
export function dispose(marks: readonly IDisposable[]) {
  for (const mark of marks) {
    mark.dispose();
  }
}

const HEX = /^#[0-9a-f]{6}$/i;

/** Campuran dua warna #RRGGBB: `amount` 0 = `base`, 1 = `color`. */
function mix(base: string, color: string, amount: number): string {
  const channel = (hex: string, i: number) => Number.parseInt(hex.slice(1 + i * 2, 3 + i * 2), 16);
  return `#${[0, 1, 2]
    .map((i) => Math.round(channel(base, i) * (1 - amount) + channel(color, i) * amount))
    .map((value) => value.toString(16).padStart(2, "0"))
    .join("")}`;
}

/**
 * Sorotan semua hasil pencarian di terminal. Latarnya kuning tema yang dicampur dengan latar terminal: cukup kuat
 * untuk terlihat, tetapi teks di atasnya tetap terbaca di tema gelap maupun terang. Hasil yang aktif lebih pekat dan
 * berbingkai kuning terang. xterm hanya menerima bentuk #RRGGBB; latar transparan (#RRGGBBAA) diambil warnanya saja.
 */
export function searchDecorations(theme: Pick<ITheme, "yellow" | "brightYellow" | "background"> | undefined) {
  const pick = (color: string | undefined, fallback: string) => {
    const rgb = color?.slice(0, 7);
    return rgb && HEX.test(rgb) ? rgb : fallback;
  };
  const background = pick(theme?.background, "#000000");
  const match = pick(theme?.yellow, "#c19c00");
  const active = pick(theme?.brightYellow, "#f9f1a5");
  return {
    matchBackground: mix(background, match, 0.3),
    matchBorder: match,
    matchOverviewRuler: match,
    activeMatchBackground: mix(background, match, 0.6),
    activeMatchBorder: active,
    activeMatchColorOverviewRuler: active,
  };
}
