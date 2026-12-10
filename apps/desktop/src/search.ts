import type { ITheme } from "@xterm/xterm";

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

const HEX = /^#[0-9a-f]{6}$/i;

/**
 * Sorotan semua hasil pencarian di terminal: hanya bingkai, supaya warna teks tetap terbaca. Warnanya kuning tema
 * terminal; xterm hanya menerima bentuk #RRGGBB.
 */
export function searchDecorations(theme: Pick<ITheme, "yellow" | "brightYellow"> | undefined) {
  const pick = (color: string | undefined, fallback: string) => (color && HEX.test(color) ? color : fallback);
  const match = pick(theme?.yellow, "#c19c00");
  const active = pick(theme?.brightYellow, "#f9f1a5");
  return {
    matchBorder: match,
    matchOverviewRuler: match,
    activeMatchBorder: active,
    activeMatchColorOverviewRuler: active,
  };
}
