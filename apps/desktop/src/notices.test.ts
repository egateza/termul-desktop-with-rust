import { expect, test } from "vitest";
import { addNotice, type Notice } from "./notices";

const notice = (id: number, text: string, failed = false): Notice => ({ id, text, failed, keep: false });
const ids = (notices: Notice[]) => notices.map(({ id }) => id);

test("pesan yang sama menggantikan yang lama, bukan ditumpuk", () => {
  const shown = [notice(1, "a"), notice(2, "b")];
  expect(ids(addNotice(shown, notice(3, "a")))).toEqual([2, 3]);
  expect(ids(addNotice(shown, notice(3, "a", true)))).toEqual([1, 2, 3]);
});

test("jumlahnya dibatasi, yang paling lama dibuang", () => {
  const all = [1, 2, 3, 4, 5, 6].map((id) => notice(id, `pesan ${id}`));
  expect(ids(all.reduce(addNotice, []))).toEqual([3, 4, 5, 6]);
});
