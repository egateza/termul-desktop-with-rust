import { expect, test } from "vitest";
import { matchesWords } from "./search";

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
