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

/** Profil host tanpa secret: password dan passphrase diminta Rust lewat dialog native. */
export interface HostInput {
  name: string;
  /** Path seperti `Produksi/Backend`. */
  group: string;
  host: string;
  port: number;
  username: string;
  /** `AGENT` = key default di ~/.ssh, lalu password. */
  authMethod: "KEY" | "AGENT" | "PASSWORD";
  privateKeyPath: string | null;
  jumpHostId: string | null;
  environment: "PROD" | "STAGING" | "DEV" | "NONE";
  initialDirectory: string | null;
  notes: string | null;
  /** `null` = mengikuti environment. */
  sensitive: boolean | null;
}

export interface Host extends HostInput {
  id: string;
  /** Keputusan akhir dari `sensitive` dan `environment`. */
  guarded: boolean;
}

export interface HostGroup {
  name: string;
  hosts: Host[];
}

export interface ImportResult {
  groups: HostGroup[];
  hosts: { added: number; existing: number; skipped: { name: string; reason: string }[] };
  keysAdded: number;
  keysSkipped: number;
}

export function listHosts(): Promise<HostGroup[]> {
  return invoke("host_list");
}

/** Tanpa `id` berarti host baru. */
export function saveHost(host: HostInput | Host): Promise<HostGroup[]> {
  return invoke("host_save", { host });
}

export function deleteHost(id: string): Promise<HostGroup[]> {
  return invoke("host_delete", { id });
}

export function importHosts(): Promise<ImportResult> {
  return invoke("host_import");
}

/** `missing` = versi Java tidak punya vault, `kept` = user memilih vault yang sekarang. */
export type VaultImport = "missing" | "imported" | "unchanged" | "kept";

/** Menyalin vault versi Java tanpa membukanya. */
export function importVault(): Promise<VaultImport> {
  return invoke("vault_import");
}

export interface TerminalSize {
  columns: number;
  rows: number;
}

export type TabState = "connected" | "ended";

export interface TerminalSession {
  /** Dipanggil lagi untuk menyambung ulang setelah `ended`. */
  open(
    size: TerminalSize,
    onOutput: (data: ArrayBuffer) => void,
    onState: (state: TabState) => void,
  ): Promise<void>;
  input(data: string): Promise<void>;
  resize(size: TerminalSize): Promise<void>;
  /** Memberi tahu Rust bahwa output sebanyak ini sudah diproses. */
  ack(bytes: number): Promise<void>;
  close(): Promise<void>;
}

export function sshSession(id: number, host: string): TerminalSession {
  return {
    open: (size, onOutput, onState) =>
      invoke("ssh_open", {
        id,
        host,
        ...size,
        onOutput: new Channel<ArrayBuffer>(onOutput),
        onState: new Channel<TabState>(onState),
      }),
    input: (data) => invoke("ssh_input", { id, data }),
    resize: (size) => invoke("ssh_resize", { id, ...size }),
    ack: (bytes) => invoke("ssh_ack", { id, bytes }),
    close: () => invoke("ssh_close", { id }),
  };
}
