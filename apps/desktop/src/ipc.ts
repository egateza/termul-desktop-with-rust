import { Channel, invoke } from "@tauri-apps/api/core";

// Satu-satunya pintu ke Rust. Tipe di sini harus sama dengan src-tauri/src/.

export interface AppInfo {
  version: string;
  configDir: string;
}

export function getAppInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("app_info");
}

export type MaxButtonLook = "normal" | "hover" | "pressed";
export type WindowUiEvent =
  | { kind: "maximized"; value: boolean }
  | { kind: "maxButton"; value: MaxButtonLook };
export type WindowAction = "minimize" | "toggleMaximize" | "close";
export type Backdrop = "none" | "blur" | "acrylic" | "mica";

/** Menampilkan window. Hasilnya milidetik sejak proses mulai. */
export function windowReady(onEvent: (event: WindowUiEvent) => void): Promise<number> {
  return invoke<number>("window_ready", { onEvent: new Channel<WindowUiEvent>(onEvent) });
}

export function windowAction(action: WindowAction): Promise<void> {
  return invoke("window_action", { action });
}

/** Area dalam piksel CSS; dikonversi ke piksel fisik di sini. */
export function setMaxButtonBounds(rect: DOMRect): Promise<void> {
  const scale = window.devicePixelRatio;
  return invoke("window_max_button_bounds", {
    x: Math.round(rect.x * scale),
    y: Math.round(rect.y * scale),
    width: Math.round(rect.width * scale),
    height: Math.round(rect.height * scale),
  });
}

export function setBackdrop(backdrop: Backdrop): Promise<void> {
  return invoke("window_backdrop", { backdrop });
}

export interface UiPalette {
  accent: string | null;
  background: string | null;
  foreground: string | null;
  selection: string | null;
  border: string | null;
  surface: string | null;
  secondary: string | null;
  danger: string | null;
  radius: number | null;
}

export interface ThemeStyle {
  preset: "termul" | "bootstrap" | "carbon" | "neobrutalism";
  tabs: "pill" | "underline" | "folder" | "block" | null;
  buttons: "outline" | "solid" | "soft" | null;
  fields: "box" | "underline" | null;
  density: "compact" | "normal" | "spacious" | null;
  shadow: "none" | "soft" | "hard" | null;
  borderWidth: number | null;
  font: string | null;
  weight: "normal" | "medium" | "bold" | null;
}

export interface Theme {
  id: string;
  name: string;
  base: "dark" | "light";
  ui: UiPalette;
  style: ThemeStyle;
  terminal: {
    background: string;
    foreground: string;
    selection: string;
    cursor: string | null;
    ansi: string[];
  };
  custom: boolean;
}

export interface ThemeCatalog {
  themes: Theme[];
  problems: { file: string; message: string }[];
}

export interface ThemeState {
  catalog: ThemeCatalog;
  selected: string;
  defaultId: string;
}

export function setWindowBase(scheme: Theme["base"]): Promise<void> {
  return invoke("window_color_scheme", { scheme });
}

/** `onChange` dipanggil setiap kali file di folder tema berubah. */
export function themeState(onChange: (catalog: ThemeCatalog) => void): Promise<ThemeState> {
  return invoke<ThemeState>("theme_state", { onChange: new Channel<ThemeCatalog>(onChange) });
}

export function selectTheme(id: string): Promise<void> {
  return invoke("theme_select", { id });
}

export function duplicateTheme(
  id: string,
): Promise<{ id: string; path: string; catalog: ThemeCatalog }> {
  return invoke("theme_duplicate", { id });
}

export type SshAuth = { kind: "key"; path: string } | { kind: "password" } | { kind: "defaultKeys" };

/** Tanpa secret: password dan passphrase diminta Rust lewat dialog native. */
export interface SshTarget {
  host: string;
  port: number;
  username: string;
  auth: SshAuth;
  jump: SshTarget | null;
}

export interface TerminalSize {
  columns: number;
  rows: number;
}

/** Yang ada di belakang satu terminal. */
export interface TerminalSession {
  open(size: TerminalSize, onOutput: (data: ArrayBuffer) => void): Promise<void>;
  input(data: string): Promise<void>;
  resize(size: TerminalSize): Promise<void>;
  /** Memberi tahu Rust bahwa output sebanyak ini sudah diproses. */
  ack(bytes: number): Promise<void>;
  close(): Promise<void>;
}

export function sshSession(id: number, target: SshTarget): TerminalSession {
  return {
    open: (size, onOutput) =>
      invoke("ssh_open", { id, target, ...size, onOutput: new Channel<ArrayBuffer>(onOutput) }),
    input: (data) => invoke("ssh_input", { id, data }),
    resize: (size) => invoke("ssh_resize", { id, ...size }),
    ack: (bytes) => invoke("ssh_ack", { id, bytes }),
    close: () => invoke("ssh_close", { id }),
  };
}

// Generator output deras, dibuang setelah M2.

export function stressSession(id: number): TerminalSession {
  return {
    open: (_size, onOutput) =>
      invoke("stress_open", { id, onOutput: new Channel<ArrayBuffer>(onOutput) }),
    input: (data) => invoke("stress_input", { id, data }),
    resize: () => Promise.resolve(),
    ack: (bytes) => invoke("stress_ack", { id, bytes }),
    close: () => invoke("stress_close", { id }),
  };
}

export function stressFlood(id: number): Promise<void> {
  return invoke("stress_flood", { id });
}
