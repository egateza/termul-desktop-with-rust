import type { LogEntry } from "./ipc";

/** Sama dengan batas di logging.rs. */
const MAX_ENTRIES = 1000;

/**
 * Catatan yang tampil setelah user membersihkan panel log: hanya yang datang sesudah catatan `clearedAfter`. File log
 * tidak ikut dibersihkan. Id catatan selalu naik, jadi cukup id terakhir yang diingat.
 */
export function afterClear(entries: LogEntry[], clearedAfter: number | null): LogEntry[] {
  return clearedAfter === null ? entries : entries.filter(({ id }) => id > clearedAfter);
}

/** Catatan baru bisa tiba lebih dulu daripada daftar awalnya. */
export function mergeEntries(existing: LogEntry[], added: LogEntry[]): LogEntry[] {
  const entries = new Map([...existing, ...added].map((entry) => [entry.id, entry]));
  return [...entries.values()].sort((a, b) => a.id - b.id).slice(-MAX_ENTRIES);
}
