import { expect, it } from "vitest";
import { pasteLines, pastePreview, runsImmediately } from "./paste";

it("baris baru apa pun dianggap bisa langsung berjalan", () => {
  expect(runsImmediately("ls -la")).toBe(false);
  for (const text of ["ls\n", "ls\r", "a\r\nb"]) {
    expect(runsImmediately(text)).toBe(true);
  }
});

it("menghitung baris tanpa baris kosong di akhir", () => {
  expect(pasteLines("a\r\nb\rc\n\n")).toEqual(["a", "b", "c"]);
});

it("pratinjau dipotong dan menyebut baris yang tersembunyi", () => {
  const lines = ["x".repeat(500), ...Array.from({ length: 9 }, (_, index) => `baris ${index}`)];
  const preview = pastePreview(lines, (hidden) => `+${hidden}`).split("\n");
  expect(preview).toHaveLength(9);
  expect(preview[0]).toBe(`${"x".repeat(120)}…`);
  expect(preview[8]).toBe("+2");
  expect(pastePreview(["a"], () => "tidak dipakai")).toBe("a");
});
