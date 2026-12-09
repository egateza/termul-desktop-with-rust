import type { EditRow } from "./ipc";

/**
 * Konfirmasi sebelum menutup tab atau TermUL, seperti versi Java. Tab hanya ditanyakan kalau masih ada yang aktif;
 * TermUL selalu ditanyakan, dengan daftar yang masih aktif kalau ada.
 */

export interface OpenTab {
  id: number;
  hostId: string;
  name: string;
  address: string;
  connected: boolean;
  /** Unggahan dan unduhan yang masih berjalan di panel file tab ini. */
  transfers: number;
}

/**
 * Edit yang ikut ditutup bersama tab-tab ini: edit milik host yang tidak punya tab lain lagi sesudahnya (lihat
 * `ssh_close`).
 */
export function editsClosedBy(
  tabs: readonly OpenTab[],
  closing: readonly OpenTab[],
  edits: readonly EditRow[],
): EditRow[] {
  const closingIds = new Set(closing.map((tab) => tab.id));
  const remaining = new Set(tabs.filter((tab) => !closingIds.has(tab.id)).map((tab) => tab.hostId));
  const closingHosts = new Set(closing.map((tab) => tab.hostId));
  return edits.filter((edit) => closingHosts.has(edit.host) && !remaining.has(edit.host));
}

export function tabsNeedConfirm(closing: readonly OpenTab[], closedEdits: readonly EditRow[]): boolean {
  return closing.some((tab) => tab.connected || tab.transfers > 0) || closedEdits.length > 0;
}

export type ActiveWork =
  | { kind: "session"; name: string; address: string }
  | { kind: "transfers"; name: string; count: number }
  | { kind: "edit"; path: string; address: string; unsynced: boolean };

/** Yang masih berjalan di tab-tab ini dan di edit ini, yang akan berhenti kalau semuanya ditutup. */
export function activeWork(tabs: readonly OpenTab[], edits: readonly EditRow[]): ActiveWork[] {
  const work: ActiveWork[] = [];
  for (const { name, address, connected, transfers } of tabs) {
    if (connected) {
      work.push({ kind: "session", name, address });
    }
    if (transfers > 0) {
      work.push({ kind: "transfers", name, count: transfers });
    }
  }
  for (const { path, address, status } of edits) {
    work.push({ kind: "edit", path, address, unsynced: status !== "editing" });
  }
  return work;
}
