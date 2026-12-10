import { expect, test } from "vitest";
import { matchesWords, searchDecorations } from "./search";

test("setiap kata harus ada di salah satu kolom, tanpa peduli huruf besar/kecil", () => {
  const fields = ["Buka Pengaturan", "Ctrl+,"];
  expect(matchesWords(fields, "pengaturan")).toBe(true);
  expect(matchesWords(fields, "BUKA ctrl")).toBe(true);
  expect(matchesWords(fields, "  buka   pengaturan ")).toBe(true);
  expect(matchesWords(fields, "buka terminal")).toBe(false);
});

test("query kosong cocok dengan semuanya", () => {
  expect(matchesWords(["apa saja"], "")).toBe(true);
  expect(matchesWords([], "")).toBe(true);
});

test("kata tidak boleh menyeberang antar kolom", () => {
  expect(matchesWords(["Ctrl", "K"], "ctrlk")).toBe(false);
});

test("sorotan pencarian memakai kuning tema, atau cadangan kalau bukan #RRGGBB", () => {
  expect(searchDecorations({ yellow: "#aabbcc", brightYellow: "#ddeeff" })).toMatchObject({
    matchBorder: "#aabbcc",
    activeMatchBorder: "#ddeeff",
  });
  const fallback = searchDecorations({ yellow: "rgba(1,2,3,0.5)", brightYellow: undefined });
  expect(fallback.matchBorder).toMatch(/^#[0-9a-f]{6}$/i);
  expect(fallback.activeMatchColorOverviewRuler).toMatch(/^#[0-9a-f]{6}$/i);
  expect(searchDecorations(undefined).matchOverviewRuler).toMatch(/^#[0-9a-f]{6}$/i);
});
