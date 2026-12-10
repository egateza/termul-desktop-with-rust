import { expect, it } from "vitest";
import { cycledTab, numberedTab, toggledTab } from "./tabs";

it("panel file dibuka dan ditutup per tab, tanpa mengubah tab lain", () => {
  expect(toggledTab([], 3)).toEqual([3]);
  expect(toggledTab([3, 5], 3)).toEqual([5]);
  expect(toggledTab([5], 3)).toEqual([5, 3]);
});

it("tab berikutnya dan sebelumnya berputar di ujung", () => {
  const ids = [4, 7, 9];
  expect(cycledTab(ids, 4, 1)).toBe(7);
  expect(cycledTab(ids, 9, 1)).toBe(4);
  expect(cycledTab(ids, 4, -1)).toBe(9);
  expect(cycledTab(ids, 7, -1)).toBe(4);
});

it("tanpa tab lain tidak ada yang dipilih", () => {
  expect(cycledTab([], 0, 1)).toBeNull();
  expect(cycledTab([4], 4, 1)).toBeNull();
});

it("tab aktif yang tidak ditemukan dihitung dari tab pertama", () => {
  expect(cycledTab([4, 7], 0, 1)).toBe(7);
});

it("nomor tab dihitung dari 1 dan tab yang belum ada diabaikan", () => {
  expect(numberedTab([4, 7, 9], 1)).toBe(4);
  expect(numberedTab([4, 7, 9], 3)).toBe(9);
  expect(numberedTab([4, 7, 9], 4)).toBeNull();
});
