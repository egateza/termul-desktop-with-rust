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

export type SortKey = "name" | "size" | "modified" | "mode";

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
    // Ukuran folder hanya ukuran daftar isinya, jadi tidak dipakai mengurutkan.
    const difference = key === "size" && isFolder ? 0 : (a[key] ?? 0) - (b[key] ?? 0);
    return difference * direction || byName;
  });
}
