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

/** Edit yang ikut ditutup bersama tab ini: hanya kalau ini tab terakhir untuk host-nya (lihat `ssh_close`). */
export function editsClosedBy(tabs: readonly OpenTab[], closing: OpenTab, edits: readonly EditRow[]): EditRow[] {
  const others = tabs.some((tab) => tab.id !== closing.id && tab.hostId === closing.hostId);
  return others ? [] : edits.filter((edit) => edit.host === closing.hostId);
}

export function tabNeedsConfirm(tab: OpenTab, closedEdits: readonly EditRow[]): boolean {
  return tab.connected || tab.transfers > 0 || closedEdits.length > 0;
}

export type ActiveWork =
  | { kind: "session"; name: string; address: string }
  | { kind: "transfers"; name: string; count: number }
  | { kind: "edit"; path: string; address: string; unsynced: boolean };

/** Yang masih berjalan dan akan berhenti kalau TermUL ditutup. */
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
