import { expect, it } from "vitest";
import type { LogEntry } from "./ipc";
import { afterClear, mergeEntries } from "./log";

const entry = (id: number): LogEntry => ({ id, time: "2026-12-08T00:00:00Z", level: "INFO", text: `${id}` });
const ids = (entries: LogEntry[]) => entries.map(({ id }) => id);

it("catatan yang tiba sebelum daftar awal tetap urut dan tidak dobel", () => {
  const live = mergeEntries([], [entry(3)]);
  expect(ids(mergeEntries(live, [entry(1), entry(2), entry(3)]))).toEqual([1, 2, 3]);
});

it("hanya menyimpan 1.000 yang terbaru", () => {
  const merged = mergeEntries(Array.from({ length: 1000 }, (_, id) => entry(id)), [entry(1000)]);
  expect(merged).toHaveLength(1000);
  expect(merged[0]?.id).toBe(1);
});

it("setelah dibersihkan hanya catatan baru yang tampil", () => {
  const entries = [entry(1), entry(2), entry(3)];
  expect(ids(afterClear(entries, null))).toEqual([1, 2, 3]);
  expect(ids(afterClear(entries, 2))).toEqual([3]);
  expect(afterClear(entries, 3)).toEqual([]);
});
