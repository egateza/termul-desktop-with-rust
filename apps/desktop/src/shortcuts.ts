/**
 * Shortcut yang bisa diganti user. Kombinasi ditulis seperti `Ctrl+Shift+P`, dan tombolnya dibaca dari posisinya di
 * keyboard (`event.code`), jadi tetap sama walaupun layout keyboard-nya berbeda.
 *
 * Shortcut di dalam dialog, misalnya Ctrl+F di Kelola host, tidak termasuk: hanya berlaku di dialog itu.
 */

/** Berlaku di mana saja selama tidak ada dialog terbuka. */
export const GLOBAL_ACTIONS = [
  "openManager",
  "openSettings",
  "toggleSidebar",
  "toggleFiles",
  "openEdits",
  "openSnippets",
  "fontBigger",
  "fontSmaller",
  "fontReset",
  "closeTab",
  "nextTab",
  "previousTab",
  "duplicateTab",
  "reconnect",
] as const;
/** Berlaku saat terminal difokus. */
export const TERMINAL_ACTIONS = ["injectSudo", "injectRoot", "terminalSearch", "snippetMenu", "copy"] as const;
export const ACTIONS = [...GLOBAL_ACTIONS, ...TERMINAL_ACTIONS] as const;

export type GlobalAction = (typeof GLOBAL_ACTIONS)[number];
export type TerminalAction = (typeof TERMINAL_ACTIONS)[number];
export type Action = (typeof ACTIONS)[number];

export const DEFAULT_SHORTCUTS: Record<Action, string> = {
  openManager: "Ctrl+Shift+H",
  openSettings: "Ctrl+,",
  // Bukan Ctrl+B, yang dipakai tmux sebagai prefix.
  toggleSidebar: "Ctrl+Shift+B",
  toggleFiles: "Ctrl+Shift+F",
  openEdits: "Ctrl+Shift+E",
  openSnippets: "Ctrl+Shift+S",
  fontBigger: "Ctrl+=",
  fontSmaller: "Ctrl+-",
  fontReset: "Ctrl+0",
  closeTab: "Ctrl+Shift+W",
  nextTab: "Ctrl+Tab",
  previousTab: "Ctrl+Shift+Tab",
  duplicateTab: "Ctrl+Shift+D",
  reconnect: "Ctrl+F5",
  injectSudo: "Ctrl+Shift+P",
  injectRoot: "Ctrl+Shift+R",
  terminalSearch: "Ctrl+F",
  snippetMenu: "Ctrl+Shift+Space",
  copy: "Ctrl+Shift+C",
};

/** Menutup TermUL, seperti window Windows lainnya. */
export const CLOSE_WINDOW = "Alt+F4";

/** Ctrl+1 sampai Ctrl+9: langsung ke tab ke-N, seperti versi Java. */
/** Shortcut ke tab ke-1 sampai ke-9. */
export const TAB_NUMBERS = Array.from({ length: 9 }, (_, index) => `Ctrl+${index + 1}`);

/** Nomor tab untuk kombinasi ini (1 sampai 9), atau `null` kalau bukan shortcut pindah tab. */
export function tabNumberOf(combo: string | null): number | null {
  const index = combo ? TAB_NUMBERS.indexOf(combo) : -1;
  return index < 0 ? null : index + 1;
}

/**
 * Tidak bisa dipindah: menempel dan Ctrl+Insert sebagai cadangan salin (dipakai browser dan xterm.js), menutup window,
 * dan pindah ke tab ke-N.
 */
export const RESERVED = ["Ctrl+Shift+V", "Shift+Insert", "Ctrl+Insert", CLOSE_WINDOW, ...TAB_NUMBERS];

/** Ukuran font terminal: batas dan nilai bawaan, sama dengan di Rust. */
export const FONT_SIZE = { min: 8, max: 32, initial: 14 } as const;

const KEY_NAMES: Record<string, string> = {
  Comma: ",",
  Period: ".",
  Slash: "/",
  Semicolon: ";",
  Quote: "'",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Backquote: "`",
  Minus: "-",
  Equal: "=",
  NumpadAdd: "Num+",
  NumpadSubtract: "Num-",
};

const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "ShiftLeft",
  "ShiftRight",
  "AltLeft",
  "AltRight",
  "MetaLeft",
  "MetaRight",
]);

type KeyLike = Pick<KeyboardEvent, "code" | "ctrlKey" | "shiftKey" | "altKey" | "metaKey">;

/** Nama tombolnya saja, atau `null` kalau yang ditekan hanya tombol modifier. */
function keyName(code: string): string | null {
  if (MODIFIER_CODES.has(code)) {
    return null;
  }
  if (code.startsWith("Key") || code.startsWith("Digit")) {
    return code.slice(code.startsWith("Key") ? 3 : 5);
  }
  return KEY_NAMES[code] ?? code;
}

/** Kombinasi dari sebuah event keyboard, misalnya `Ctrl+Shift+P`. `null` kalau baru modifier yang ditekan. */
export function comboOf(event: KeyLike): string | null {
  const key = keyName(event.code);
  if (!key) {
    return null;
  }
  const parts = [
    event.ctrlKey && "Ctrl",
    event.altKey && "Alt",
    event.shiftKey && "Shift",
    event.metaKey && "Win",
    key,
  ];
  return parts.filter(Boolean).join("+");
}

/**
 * Shortcut tiap aksi: bawaan, ditimpa pilihan user. String kosong berarti tidak ada. Aksi di `disabled` ikut kosong,
 * jadi berikan `disabled` untuk shortcut yang dijalankan, dan jangan berikan untuk menampilkan kombinasinya.
 */
export function resolveShortcuts(
  custom: Readonly<Record<string, string>>,
  disabled: readonly string[] = [],
): Record<Action, string> {
  const resolved = { ...DEFAULT_SHORTCUTS };
  for (const action of ACTIONS) {
    const chosen = disabled.includes(action) ? "" : custom[action];
    if (chosen !== undefined) {
      resolved[action] = chosen;
    }
  }
  return resolved;
}

/** Daftar aksi yang dinonaktifkan setelah `action` diaktifkan atau dinonaktifkan. Kombinasinya tidak berubah. */
export function withDisabled(disabled: readonly string[], action: Action, off: boolean): string[] {
  const others = disabled.filter((name) => name !== action);
  return off ? [...others, action] : others;
}

/** Aksi untuk kombinasi ini, kalau ada. */
export function actionFor(bindings: Readonly<Record<Action, string>>, combo: string | null): Action | null {
  if (!combo) {
    return null;
  }
  return ACTIONS.find((action) => bindings[action] === combo) ?? null;
}

export type ComboProblem =
  | { kind: "reserved" }
  /** Tanpa Ctrl atau Alt, tombol huruf dan angka akan menghalangi mengetik di terminal. */
  | { kind: "needsModifier" }
  | { kind: "taken"; by: Action };

/** Alasan kombinasi ini tidak bisa dipakai untuk `action`, atau `null` kalau boleh. */
export function comboProblem(
  bindings: Readonly<Record<Action, string>>,
  action: Action,
  combo: string,
): ComboProblem | null {
  if (RESERVED.includes(combo)) {
    return { kind: "reserved" };
  }
  const parts = combo.split("+");
  const key = combo.endsWith("++") ? "+" : (parts.at(-1) ?? "");
  const isFunctionKey = /^F\d{1,2}$/.test(key);
  if (!isFunctionKey && !parts.includes("Ctrl") && !parts.includes("Alt")) {
    return { kind: "needsModifier" };
  }
  const by = actionFor(bindings, combo);
  return by && by !== action ? { kind: "taken", by } : null;
}

/** Pilihan user setelah `action` diganti ke `combo`. Kombinasi yang sama dengan bawaan tidak perlu disimpan. */
export function withShortcut(
  custom: Readonly<Record<string, string>>,
  action: Action,
  combo: string | null,
): Record<string, string> {
  const next = { ...custom };
  if (combo === null || combo === DEFAULT_SHORTCUTS[action]) {
    delete next[action];
  } else {
    next[action] = combo;
  }
  return next;
}

export function isGlobal(action: Action): action is GlobalAction {
  return (GLOBAL_ACTIONS as readonly string[]).includes(action);
}

/** Ukuran font terminal berikutnya untuk aksi zoom. */
export function zoomed(size: number, action: "fontBigger" | "fontSmaller" | "fontReset"): number {
  const next = action === "fontReset" ? FONT_SIZE.initial : size + (action === "fontBigger" ? 1 : -1);
  return Math.min(FONT_SIZE.max, Math.max(FONT_SIZE.min, next));
}
