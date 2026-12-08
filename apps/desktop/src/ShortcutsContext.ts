import { createContext, useContext } from "react";
import { type Action, DEFAULT_SHORTCUTS } from "./shortcuts";

/** Shortcut yang sedang berlaku, setelah pilihan user. */
export const ShortcutsContext = createContext<Readonly<Record<Action, string>>>(DEFAULT_SHORTCUTS);

/** Kombinasi untuk `action`; kosong kalau dimatikan. */
export function useShortcut(action: Action): string {
  return useContext(ShortcutsContext)[action];
}

/** `teks (Ctrl+X)`, atau teksnya saja kalau shortcut-nya dimatikan. */
export function withKey(text: string, combo: string): string {
  return combo ? `${text} (${combo})` : text;
}
