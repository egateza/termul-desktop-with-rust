import type { SnippetCategory, SnippetCorner, SnippetInput } from "./ipc";

const VARIABLE = /\$\{([A-Za-z_][A-Za-z0-9_]*)\}/g;

/**
 * Nama variabel `${nama}` di perintah, urut kemunculan pertama. Hanya untuk menampilkan kolom nilai bawaan di form;
 * yang menentukan isi perintah saat dipakai adalah Rust (`termul_core::snippets`).
 */
export function variableNames(command: string): string[] {
  return [...new Set(Array.from(command.matchAll(VARIABLE), (match) => match[1] ?? ""))];
}

/** Cocok kalau judul atau perintahnya mengandung `query`, tanpa membedakan huruf besar/kecil. */
export function matchesSnippet(snippet: Pick<SnippetInput, "title" | "command">, query: string): boolean {
  const wanted = query.trim().toLowerCase();
  return !wanted || `${snippet.title} ${snippet.command}`.toLowerCase().includes(wanted);
}

export interface SnippetSection<T> {
  /** `favorites`, `uncategorized`, atau id kategori. */
  key: string;
  label: string;
  items: T[];
}

/**
 * Kelompok di menu snippet, seperti versi Java: Favorit, lalu tiap kategori sesuai urutannya, lalu Tanpa kategori.
 * Favorit hanya muncul di kelompok Favorit. Kelompok yang kosong tidak ikut.
 */
export function snippetSections<T extends Pick<SnippetInput, "favorite" | "category">>(
  snippets: T[],
  categories: SnippetCategory[],
  labels: { favorites: string; uncategorized: string },
): SnippetSection<T>[] {
  const known = new Set(categories.map(({ id }) => id));
  const sections: SnippetSection<T>[] = [
    { key: "favorites", label: labels.favorites, items: snippets.filter(({ favorite }) => favorite) },
    ...categories.map(({ id, name }) => ({
      key: id,
      label: name,
      items: snippets.filter((s) => !s.favorite && s.category === id),
    })),
    {
      key: "uncategorized",
      label: labels.uncategorized,
      items: snippets.filter((s) => !s.favorite && !known.has(s.category)),
    },
  ];
  return sections.filter(({ items }) => items.length > 0);
}

/** Jumlah baris perintah. */
export function lineCount(command: string): number {
  return command.split("\n").length;
}

/**
 * Geseran minimum (per sumbu) sebelum tekan-lepas pada tombol snippet dianggap seret, bukan klik. Seperti versi Java:
 * klik dengan touchpad atau layar ber-scaling sering bergeser beberapa piksel.
 */
export const DRAG_THRESHOLD = 8;
/** Seret yang berakhir di sudut asal dengan geseran sekecil ini dianggap klik, jadi menu tetap dibuka. */
export const CLICK_SLOP = 24;

export function isDrag(dx: number, dy: number, threshold: number): boolean {
  return Math.abs(dx) >= threshold || Math.abs(dy) >= threshold;
}

/** Sudut `area` yang paling dekat dengan titik tengah tombol. */
export function nearestCorner(
  area: { left: number; top: number; width: number; height: number },
  center: { x: number; y: number },
): SnippetCorner {
  const vertical = center.y < area.top + area.height / 2 ? "top" : "bottom";
  const horizontal = center.x < area.left + area.width / 2 ? "left" : "right";
  return `${vertical}-${horizontal}`;
}
