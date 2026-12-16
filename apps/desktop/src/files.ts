import type { RemoteEntry } from "./ipc";

/** Path di server selalu memakai `/`. */
export function childPath(directory: string, name: string): string {
  return directory.endsWith("/") ? directory + name : `${directory}/${name}`;
}

export function parentPath(path: string): string {
  return path.slice(0, path.lastIndexOf("/")) || "/";
}

export function baseName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1) || path;
}

/** Bagian-bagian path absolut untuk breadcrumb, dari `/` sampai folder itu sendiri. */
export function crumbs(path: string): { name: string; path: string }[] {
  const parts = path.split("/").filter(Boolean);
  return [
    { name: "/", path: "/" },
    ...parts.map((name, index) => ({ name, path: `/${parts.slice(0, index + 1).join("/")}` })),
  ];
}

/** Seperti `crumbs`, untuk path di PC: `C:\Users\ega` atau `\\server\share\a`. */
export function localCrumbs(path: string): { name: string; path: string }[] {
  const root = /^\\\\[^\\]+\\[^\\]+/.exec(path)?.[0] ?? /^[A-Za-z]:/.exec(path)?.[0];
  if (root === undefined) {
    return crumbs(path);
  }
  const base = `${root}\\`;
  const parts = path.slice(root.length).split(/[\\/]/).filter(Boolean);
  return [
    { name: root, path: base },
    ...parts.map((name, index) => ({ name, path: base + parts.slice(0, index + 1).join("\\") })),
  ];
}

/** Path di PC dari folder `current` dan `typed`, yang boleh absolut atau relatif. */
export function localPath(current: string, typed: string): string {
  const path = typed.trim();
  if (/^[A-Za-z]:$/.test(path)) {
    return `${path}\\`;
  }
  if (/^[A-Za-z]:[\\/]/.test(path) || path.startsWith("\\\\") || path.startsWith("/")) {
    return path;
  }
  return path ? `${current.replace(/[\\/]+$/, "")}\\${path}` : current;
}

/** Path yang diketik user. Tanpa `/` atau `~` di depan, dihitung dari folder yang sedang tampil. */
export function typedPath(current: string, typed: string): string {
  const path = typed.trim();
  if (!path) {
    return current;
  }
  return path.startsWith("/") || path.startsWith("~") ? path : childPath(current, path);
}

/**
 * Nama dari server untuk ditampilkan. Karakter kontrol dan pembalik arah teks diganti, karena bisa membuat sebuah nama
 * terlihat sebagai nama lain.
 */
export function printable(name: string): string {
  return name.replace(/[\p{Cc}\u200e\u200f\u2028-\u202e\u2066-\u2069]/gu, "\ufffd");
}

/** Path panjang dipotong di depan supaya menu tidak terlalu lebar: `…/var/www/app`. */
export function shortPath(path: string, length = 40): string {
  const characters = [...path];
  return characters.length <= length ? path : `…${characters.slice(characters.length - length + 1).join("")}`;
}

/** Nama yang bisa dibuat di server. Rust memeriksanya lagi. */
export function isNewName(name: string): boolean {
  return name !== "" && name !== "." && name !== ".." && !/[/\p{Cc}]/u.test(name);
}

/** Panjang nama tanpa ekstensinya, untuk dipilih saat mengganti nama. File seperti `.env` dianggap tanpa ekstensi. */
export function stemLength(name: string): number {
  const dot = name.lastIndexOf(".");
  return dot > 0 ? dot : name.length;
}

/** Izin dalam oktal, 3 atau 4 angka. */
export function parseMode(text: string): number | null {
  return /^[0-7]{3,4}$/.test(text.trim()) ? Number.parseInt(text, 8) : null;
}

/** Bit izin yang bisa dicentang, dari setuid sampai execute untuk user lain. */
export const MODE_BITS = [0o4000, 0o2000, 0o1000, 0o400, 0o200, 0o100, 0o40, 0o20, 0o10, 0o4, 0o2, 0o1] as const;

/**
 * Bit yang sama di semua mode: `true` atau `false`, atau `null` kalau berbeda atau ada mode yang tidak diketahui.
 */
export function commonBits(modes: readonly (number | null)[]): Map<number, boolean | null> {
  return new Map(
    MODE_BITS.map((bit) => {
      const values = new Set(modes.map((mode) => (mode === null ? null : (mode & bit) !== 0)));
      const [value] = values;
      return [bit, values.size === 1 && value !== undefined ? value : null];
    }),
  );
}

/** Mode baru: bit yang `null` tetap seperti `old`. `null` kalau `old` tidak diketahui padahal dibutuhkan. */
export function applyBits(old: number | null, bits: ReadonlyMap<number, boolean | null>): number | null {
  let mode = 0;
  for (const bit of MODE_BITS) {
    const wanted = bits.get(bit) ?? null;
    if (wanted === null && old === null) {
      return null;
    }
    if (wanted ?? (old !== null && (old & bit) !== 0)) {
      mode |= bit;
    }
  }
  return mode;
}

/**
 * Path untuk clipboard, satu per baris. `null` kalau ada karakter tak terlihat di dalamnya: baris baru di sebuah nama
 * membuat terminal langsung menjalankan sisanya saat ditempel.
 */
export function copyablePaths(paths: string[]): string | null {
  return paths.every((path) => printable(path) === path) ? paths.join("\n") : null;
}

const UNITS = ["B", "KB", "MB", "GB", "TB", "PB"];

export function formatSize(bytes: number, locale: string): string {
  let value = bytes;
  let unit = 0;
  // Batasnya sedikit di bawah 1024, supaya pembulatan tidak menghasilkan "1024 KB".
  while (value >= (unit === 0 ? 1024 : 1023.5) && unit < UNITS.length - 1) {
    value /= 1024;
    unit++;
  }
  const maximumFractionDigits = unit > 0 && value < 99.95 ? 1 : 0;
  return `${value.toLocaleString(locale, { maximumFractionDigits, useGrouping: false })} ${UNITS[unit]}`;
}

/** Seperti `ls -l` tanpa huruf jenisnya, misalnya `rwxr-xr-x`. */
export function formatMode(mode: number): string {
  const letters = Array.from({ length: 9 }, (_, index) =>
    mode & (0o400 >> index) ? "rwx".charAt(index % 3) : "-",
  );
  // Setuid, setgid, dan sticky menggantikan huruf `x` di kelompoknya.
  const special = [
    { bit: 0o4000, index: 2, letter: "s" },
    { bit: 0o2000, index: 5, letter: "s" },
    { bit: 0o1000, index: 8, letter: "t" },
  ];
  for (const { bit, index, letter } of special) {
    if (mode & bit) {
      letters[index] = letters[index] === "x" ? letter : letter.toUpperCase();
    }
  }
  return letters.join("");
}

/** Tanpa wildcard: sebagian nama. Dengan `*` atau `?`: seluruh nama. Huruf besar dan kecil sama. */
export function nameFilter(query: string): (name: string) => boolean {
  const text = query.trim().toLowerCase();
  if (!/[*?]/.test(text)) {
    return (name) => name.toLowerCase().includes(text);
  }
  const pattern = text
    .replace(/[\\^$.|+()[\]{}]/g, "\\$&")
    .replace(/\*+/g, ".*")
    .replaceAll("?", ".");
  const regex = new RegExp(`^${pattern}$`, "su");
  return (name) => regex.test(name.toLowerCase());
}

/** Kolom yang bisa dipilih, sesuai urutan tampilnya. Nama selalu tampil. Sama dengan daftar di Rust. */
export const FILE_COLUMNS = ["size", "modified", "mode", "owner", "group"] as const;
export type FileColumn = (typeof FILE_COLUMNS)[number];

/** Pilihan dari pengaturan, tanpa nama yang tidak dikenal, dengan urutan tetap. */
export function fileColumns(chosen: readonly string[]): FileColumn[] {
  return FILE_COLUMNS.filter((column) => chosen.includes(column));
}

/** Lebar kolom dalam em. */
export const COLUMN_WIDTHS: Record<FileColumn, number> = { size: 5.5, modified: 11, mode: 6, owner: 6, group: 6 };
/** Nama selalu mendapat sekurang-kurangnya selebar ini, dalam em. */
const NAME_MIN = 6;
/** Jarak antar kolom, padding baris, dan ikon, dalam px. Sama dengan styles.css. */
const GAP = 8;
const FIXED = 16 + 16 + GAP;

/** Kolom pilihan yang muat di lebar `width` px. Yang paling kanan disembunyikan lebih dulu. */
export function fittingColumns(columns: readonly FileColumn[], width: number, em: number): FileColumn[] {
  const shown = [...columns];
  const needed = () => FIXED + NAME_MIN * em + shown.reduce((sum, column) => sum + COLUMN_WIDTHS[column] * em + GAP, 0);
  while (shown.length > 0 && needed() > width) {
    shown.pop();
  }
  return shown;
}

export type SortKey = "name" | FileColumn;

export interface Sort {
  key: SortKey;
  descending: boolean;
}

/** Folder selalu di atas. Nilai yang sama diurutkan menurut nama. */
export function sortEntries(entries: RemoteEntry[], { key, descending }: Sort): RemoteEntry[] {
  const collator = new Intl.Collator(undefined, { numeric: true });
  const direction = descending ? -1 : 1;
  return [...entries].sort((a, b) => {
    const isFolder = a.kind === "directory";
    if (isFolder !== (b.kind === "directory")) {
      return isFolder ? -1 : 1;
    }
    const byName = collator.compare(a.name, b.name);
    if (key === "name") {
      return byName * direction;
    }
    if (key === "owner" || key === "group") {
      return collator.compare(a[key], b[key]) * direction || byName;
    }
    // Ukuran folder hanya ukuran daftar isinya, jadi tidak dipakai mengurutkan.
    const difference = key === "size" && isFolder ? 0 : (a[key] ?? 0) - (b[key] ?? 0);
    return difference * direction || byName;
  });
}
