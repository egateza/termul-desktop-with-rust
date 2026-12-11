import { expect, test } from "vitest";
import { activeWork, editsClosedBy, type OpenTab, tabsNeedConfirm } from "./closing";
import type { EditRow } from "./ipc";

const tab = (id: number, hostId: string, extra: Partial<OpenTab> = {}): OpenTab => ({
  id,
  hostId,
  name: `host-${hostId}`,
  address: `dev@${hostId}.contoh`,
  connected: false,
  transfers: 0,
  ...extra,
});

const edit = (id: number, host: string, status: EditRow["status"] = "editing"): EditRow => ({
  id,
  host,
  address: `dev@${host}.contoh`,
  path: `/srv/file-${id}`,
  status,
  message: null,
  uploaded: null,
  root: false,
  sent: null,
});

test("edit hanya ikut ditutup bersama tab terakhir host-nya", () => {
  const edits = [edit(1, "a"), edit(2, "b")];
  const first = tab(1, "a");
  const second = tab(2, "a");
  expect(editsClosedBy([first, second], [first], edits)).toEqual([]);
  expect(editsClosedBy([first], [first], edits)).toEqual([edits[0]]);
});

test("menutup beberapa tab sekaligus menutup edit host yang tidak punya tab lagi", () => {
  const edits = [edit(1, "a"), edit(2, "b"), edit(3, "c")];
  const tabs = [tab(1, "a"), tab(2, "a"), tab(3, "b"), tab(4, "c")];
  // Tutup tab lain dari tab 4: host a dan b tidak punya tab lagi, host c masih.
  expect(editsClosedBy(tabs, tabs.slice(0, 3), edits)).toEqual([edits[0], edits[1]]);
  // Tutup tab di kanan tab 1: host a masih punya tab 1.
  expect(editsClosedBy(tabs, tabs.slice(1), edits)).toEqual([edits[1], edits[2]]);
});

test("tab ditanyakan hanya kalau masih ada yang aktif", () => {
  expect(tabsNeedConfirm([tab(1, "a")], [])).toBe(false);
  expect(tabsNeedConfirm([tab(1, "a"), tab(2, "b", { connected: true })], [])).toBe(true);
  expect(tabsNeedConfirm([tab(1, "a", { transfers: 2 })], [])).toBe(true);
  expect(tabsNeedConfirm([tab(1, "a")], [edit(1, "a")])).toBe(true);
});

test("daftar yang aktif berisi sesi, transfer, dan edit, dengan edit yang belum terunggah ditandai", () => {
  const tabs = [tab(1, "a", { connected: true, transfers: 3 }), tab(2, "b")];
  const edits = [edit(1, "a"), edit(2, "b", "failed"), edit(3, "b", "uploading")];
  expect(activeWork(tabs, edits)).toEqual([
    { kind: "session", name: "host-a", address: "dev@a.contoh" },
    { kind: "transfers", name: "host-a", count: 3 },
    { kind: "edit", path: "/srv/file-1", address: "dev@a.contoh", unsynced: false },
    { kind: "edit", path: "/srv/file-2", address: "dev@b.contoh", unsynced: true },
    { kind: "edit", path: "/srv/file-3", address: "dev@b.contoh", unsynced: true },
  ]);
  expect(activeWork([tab(1, "a")], [])).toEqual([]);
});
