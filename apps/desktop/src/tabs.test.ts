import { expect, it } from "vitest";
import { cycledTab, dragLayout, insertionIndex, movedTab, numberedTab, toggledTab } from "./tabs";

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

it("posisi sisip ditentukan titik tengah tab", () => {
  const bounds = [0, 100, 200].map((left) => ({ left, width: 100 }));
  expect([-20, 49, 50, 160, 260].map((x) => insertionIndex(bounds, x))).toEqual([0, 0, 1, 2, 3]);
  expect(insertionIndex([], 10)).toBe(0);
});

it("tab yang diseret pindah ke posisi sisipnya", () => {
  const tabs = [4, 7, 9].map((id) => ({ id }));
  const order = (id: number, insertion: number) => movedTab(tabs, id, insertion).map((tab) => tab.id);
  expect(order(4, 3)).toEqual([7, 9, 4]);
  expect(order(4, 2)).toEqual([7, 4, 9]);
  expect(order(9, 0)).toEqual([9, 4, 7]);
});

it("melepas tab di tempatnya sendiri, atau tab yang sudah tertutup, tidak mengubah apa pun", () => {
  const tabs = [4, 7, 9].map((id) => ({ id }));
  expect(movedTab(tabs, 7, 1)).toBe(tabs);
  expect(movedTab(tabs, 7, 2)).toBe(tabs);
  expect(movedTab(tabs, 5, 0)).toBe(tabs);
});

it("tab lain memberi tempat begitu tepi tab yang diseret melewati tengahnya", () => {
  // Jarak antar tab 4; tab tengah lebih lebar.
  const bounds = [
    { left: 0, width: 100 },
    { left: 104, width: 200 },
    { left: 308, width: 100 },
  ];
  expect(dragLayout(bounds, 0, 0)).toEqual({ insertion: 0, shifts: [0, 0, 0] });
  expect(dragLayout(bounds, 0, 100)).toEqual({ insertion: 1, shifts: [100, 0, 0] });
  expect(dragLayout(bounds, 0, 110)).toEqual({ insertion: 2, shifts: [110, -104, 0] });
  expect(dragLayout(bounds, 2, -110)).toEqual({ insertion: 1, shifts: [0, 104, -110] });
});

it("tab yang diseret berhenti di ujung barisan dan tetap bisa mencapainya", () => {
  const bounds = [
    { left: 0, width: 200 },
    { left: 204, width: 100 },
  ];
  expect(dragLayout(bounds, 0, 999)).toEqual({ insertion: 2, shifts: [104, -204] });
  expect(dragLayout(bounds, 1, -999)).toEqual({ insertion: 0, shifts: [104, -204] });
  expect(dragLayout(bounds.slice(0, 1), 0, 50)).toEqual({ insertion: 0, shifts: [0] });
});
