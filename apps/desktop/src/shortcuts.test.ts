import { expect, test } from "vitest";
import {
  actionFor,
  comboOf,
  comboProblem,
  DEFAULT_SHORTCUTS,
  resolveShortcuts,
  RESERVED,
  tabNumberOf,
  withDisabled,
  withShortcut,
  zoomed,
} from "./shortcuts";

const key = (code: string, mods: { ctrl?: boolean; shift?: boolean; alt?: boolean } = {}) => ({
  code,
  ctrlKey: mods.ctrl ?? false,
  shiftKey: mods.shift ?? false,
  altKey: mods.alt ?? false,
  metaKey: false,
});

test("kombinasi dibaca dari posisi tombol", () => {
  expect(comboOf(key("KeyP", { ctrl: true, shift: true }))).toBe("Ctrl+Shift+P");
  expect(comboOf(key("Equal", { ctrl: true }))).toBe("Ctrl+=");
  expect(comboOf(key("Minus", { ctrl: true }))).toBe("Ctrl+-");
  expect(comboOf(key("Digit0", { ctrl: true }))).toBe("Ctrl+0");
  expect(comboOf(key("F5"))).toBe("F5");
  expect(comboOf(key("ShiftLeft", { shift: true }))).toBeNull();
});

test("pilihan user menimpa bawaan, dan string kosong mematikannya", () => {
  const bindings = resolveShortcuts({ injectSudo: "Ctrl+Alt+S", copy: "", tidakDikenal: "Ctrl+Q" });
  expect(bindings.injectSudo).toBe("Ctrl+Alt+S");
  expect(actionFor(bindings, "Ctrl+Alt+S")).toBe("injectSudo");
  expect(actionFor(bindings, "Ctrl+Shift+P")).toBeNull();
  expect(actionFor(bindings, "")).toBeNull();
  expect(actionFor(bindings, "Ctrl+Q")).toBeNull();
});

test("shortcut yang dinonaktifkan tidak berlaku, tetapi kombinasinya tetap tersimpan", () => {
  const custom = { copy: "Ctrl+Alt+C" };
  const disabled = withDisabled([], "copy", true);
  expect(disabled).toEqual(["copy"]);
  expect(withDisabled(disabled, "copy", true)).toEqual(["copy"]);

  const active = resolveShortcuts(custom, disabled);
  expect(active.copy).toBe("");
  expect(actionFor(active, "Ctrl+Alt+C")).toBeNull();
  expect(resolveShortcuts(custom).copy).toBe("Ctrl+Alt+C");

  const enabled = withDisabled(disabled, "copy", false);
  expect(enabled).toEqual([]);
  expect(actionFor(resolveShortcuts(custom, enabled), "Ctrl+Alt+C")).toBe("copy");
});

test("kombinasi yang bentrok, dipakai browser, atau tanpa Ctrl/Alt ditolak", () => {
  const bindings = resolveShortcuts({});
  expect(comboProblem(bindings, "injectSudo", "Ctrl+Shift+R")).toEqual({ kind: "taken", by: "injectRoot" });
  expect(comboProblem(bindings, "injectSudo", "Ctrl+Shift+P")).toBeNull();
  expect(comboProblem(bindings, "copy", "Ctrl+Shift+V")).toEqual({ kind: "reserved" });
  expect(comboProblem(bindings, "copy", "Alt+F4")).toEqual({ kind: "reserved" });
  expect(comboProblem(bindings, "copy", "Shift+C")).toEqual({ kind: "needsModifier" });
  expect(comboProblem(bindings, "copy", "F7")).toBeNull();
  expect(comboProblem(bindings, "copy", "Alt+C")).toBeNull();
});

test("yang sama dengan bawaan tidak disimpan", () => {
  const custom = withShortcut({}, "copy", "Ctrl+Alt+C");
  expect(custom).toEqual({ copy: "Ctrl+Alt+C" });
  expect(withShortcut(custom, "copy", DEFAULT_SHORTCUTS.copy)).toEqual({});
  expect(withShortcut(custom, "copy", null)).toEqual({});
  expect(withShortcut({}, "copy", "")).toEqual({ copy: "" });
});

test("ukuran font tetap di dalam batas", () => {
  expect(zoomed(14, "fontBigger")).toBe(15);
  expect(zoomed(32, "fontBigger")).toBe(32);
  expect(zoomed(8, "fontSmaller")).toBe(8);
  expect(zoomed(20, "fontReset")).toBe(14);
});

test("shortcut bawaan tidak ada yang kembar dan panel file sama dengan versi Java", () => {
  const combos = Object.values(DEFAULT_SHORTCUTS);
  expect(new Set(combos).size).toBe(combos.length);
  expect(DEFAULT_SHORTCUTS.toggleFiles).toBe("Ctrl+Shift+F");
  expect(DEFAULT_SHORTCUTS.openEdits).toBe("Ctrl+Shift+E");
});

test("Ctrl+1 sampai Ctrl+9 selalu pindah tab dan tidak bisa dipakai shortcut lain", () => {
  expect(tabNumberOf("Ctrl+1")).toBe(1);
  expect(tabNumberOf("Ctrl+9")).toBe(9);
  expect(tabNumberOf("Ctrl+0")).toBeNull();
  expect(tabNumberOf("Ctrl+Shift+1")).toBeNull();
  expect(tabNumberOf(null)).toBeNull();
  expect(comboProblem(DEFAULT_SHORTCUTS, "closeTab", "Ctrl+3")).toEqual({ kind: "reserved" });
});

test("shortcut bawaan tidak memakai kombinasi yang dicadangkan", () => {
  expect(Object.values(DEFAULT_SHORTCUTS).filter((combo) => RESERVED.includes(combo))).toEqual([]);
});
