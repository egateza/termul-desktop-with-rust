import type { ITheme } from "@xterm/xterm";
import type { DialogColors, TabStyle, Theme, ThemeStyle, UiPalette } from "./ipc";

// Semua warna sudah divalidasi Rust sebagai #RRGGBB, dan bentuk sebagai pilihan tertutup, jadi aman dipakai di CSS.

type Filled<T> = { [K in keyof T]: NonNullable<T[K]> };
type BaseColors = Filled<Omit<UiPalette, "radius" | "surface" | "secondary">>;
type Shape = Filled<Omit<ThemeStyle, "preset">> & { radius: number };

/** Dipakai untuk warna yang tidak diisi tema. */
const BASE: Record<Theme["base"], BaseColors> = {
  dark: {
    accent: "#4B9EFF",
    background: "#16181D",
    foreground: "#E6E6E6",
    selection: "#264F78",
    border: "#30343D",
    danger: "#F14C4C",
  },
  light: {
    accent: "#2675BF",
    background: "#F3F4F6",
    foreground: "#1F2328",
    selection: "#ADD6FF",
    border: "#D0D4DA",
    danger: "#CD3131",
  },
};

const PRESETS: Record<ThemeStyle["preset"], Shape> = {
  termul: {
    tabs: "pill",
    buttons: "outline",
    fields: "box",
    density: "normal",
    shadow: "none",
    borderWidth: 1,
    radius: 6,
    font: "Segoe UI Variable Text",
    weight: "normal",
  },
  bootstrap: {
    tabs: "folder",
    buttons: "solid",
    fields: "box",
    density: "normal",
    shadow: "none",
    borderWidth: 1,
    radius: 6,
    font: "Segoe UI",
    weight: "normal",
  },
  carbon: {
    tabs: "underline",
    buttons: "solid",
    fields: "underline",
    density: "spacious",
    shadow: "none",
    borderWidth: 1,
    radius: 0,
    font: "IBM Plex Sans",
    weight: "normal",
  },
  neobrutalism: {
    tabs: "block",
    buttons: "solid",
    fields: "box",
    density: "normal",
    shadow: "hard",
    borderWidth: 2,
    radius: 10,
    font: "Segoe UI",
    weight: "bold",
  },
};

const WEIGHTS: Record<Shape["weight"], string> = { normal: "400", medium: "600", bold: "700" };

function channels(color: string): number[] {
  return [1, 3, 5].map((start) => Number.parseInt(color.slice(start, start + 2), 16));
}

/** Luminansi relatif WCAG. */
function luminance(color: string): number {
  const [r = 0, g = 0, b = 0] = channels(color).map((value) => {
    const c = value / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

/** Warna teks di atas `background`: `preferred` kalau terbaca, kalau tidak hitam atau putih. */
function textOn(background: string, preferred: string): string {
  if (contrast(background, preferred) >= 4.5) {
    return preferred;
  }
  return contrast(background, "#FFFFFF") >= contrast(background, "#000000") ? "#FFFFFF" : "#000000";
}

function mix(a: string, b: string, amount: number): string {
  const other = channels(b);
  const mixed = channels(a).map((value, i) =>
    Math.round(value * amount + (other[i] ?? 0) * (1 - amount)),
  );
  return `#${mixed.map((value) => value.toString(16).padStart(2, "0")).join("")}`;
}

/** Nama font sebagai string CSS. Tanda kutip dibuang, karena nama font memang tidak memakainya. */
export function cssFont(name: string): string {
  return `"${name.replaceAll('"', "").replaceAll("\\", "")}"`;
}

/**
 * Font terminal beserta cadangannya. Kosong = font bawaan. `symbols` = Nerd Font untuk ikon prompt (lihat
 * `symbolFont.ts`), dipakai hanya untuk glyph yang tidak ada di font sebelumnya.
 */
export function terminalFontFamily(font: string, symbols: string | null = null): string {
  const chain = [font && cssFont(font), '"Cascadia Mono"', symbols && cssFont(symbols), "Consolas", "monospace"];
  return chain.filter(Boolean).join(", ");
}

export function themeFont({ style }: Theme): string {
  return style.font ?? PRESETS[style.preset].font;
}

/** Pilihan user menang atas tema. Kosong dan `null` mengembalikannya ke tema. */
export function applyUiFont(font: string, size: number | null): void {
  const { style } = document.documentElement;
  style.setProperty("--ui-font", font && `"${font}"`);
  style.fontSize = size === null ? "" : `${size}px`;
}

/** Warna tema setelah nilai kosong diisi dari base dan presetnya. */
function colorsOf({ base, ui, style }: Theme) {
  const colors = BASE[base];
  const preset = PRESETS[style.preset];
  const accent = ui.accent ?? colors.accent;
  const background = ui.background ?? colors.background;
  const foreground = ui.foreground ?? colors.foreground;
  const selection = ui.selection ?? colors.selection;
  const danger = ui.danger ?? colors.danger;
  const secondary = ui.secondary ?? mix(foreground, background, 0.18);
  return {
    accent,
    onAccent: textOn(accent, "#FFFFFF"),
    background,
    foreground,
    selection,
    onSelection: textOn(selection, foreground),
    border: ui.border ?? colors.border,
    surface: ui.surface ?? background,
    secondary,
    onSecondary: textOn(secondary, foreground),
    danger,
    onDanger: textOn(danger, "#FFFFFF"),
    radius: ui.radius ?? preset.radius,
  };
}

/** Warna untuk dialog native (password, konfirmasi), yang digambar Rust tanpa CSS. */
export function dialogColors(theme: Theme): DialogColors {
  const colors = colorsOf(theme);
  return {
    dark: theme.base === "dark",
    background: colors.background,
    foreground: colors.foreground,
    field: colors.surface,
    border: colors.border,
    accent: colors.accent,
    onAccent: colors.onAccent,
    danger: colors.danger,
    // Sama dengan --control-radius di styles.css.
    radius: Math.round(colors.radius / 2),
  };
}

/** Memasang tema sebagai variabel CSS dan atribut data-* di elemen root, yang dibaca styles.css. */
export function applyTheme(theme: Theme): void {
  const { base, style, terminal } = theme;
  const preset = PRESETS[style.preset];
  const root = document.documentElement;
  const colors = colorsOf(theme);
  const borderWidth = style.borderWidth ?? preset.borderWidth;

  const variables: Record<string, string> = {
    "color-scheme": base,
    "--accent": colors.accent,
    "--on-accent": colors.onAccent,
    "--background": colors.background,
    "--foreground": colors.foreground,
    "--selection": colors.selection,
    "--on-selection": colors.onSelection,
    "--border": colors.border,
    "--surface": colors.surface,
    "--secondary": colors.secondary,
    "--on-secondary": colors.onSecondary,
    "--danger": colors.danger,
    // Kuning icon aplikasi. Di tema terang dipergelap supaya garis tipisnya tetap terbaca (kontras sekitar 3,9:1).
    "--icon-accent": base === "light" ? "#b07410" : "#f0b34a",
    "--on-danger": colors.onDanger,
    "--terminal-background": terminal.background,
    "--radius": `${colors.radius}px`,
    "--border-width": `${borderWidth}px`,
    "--font": `"${themeFont(theme)}"`,
    "--weight": WEIGHTS[style.weight ?? preset.weight],
  };
  for (const [name, value] of Object.entries(variables)) {
    root.style.setProperty(name, value);
  }

  root.dataset.themeTabs = style.tabs ?? preset.tabs;
  syncTabs();
  root.dataset.buttons = style.buttons ?? preset.buttons;
  root.dataset.fields = style.fields ?? preset.fields;
  root.dataset.density = style.density ?? preset.density;
  root.dataset.shadow = style.shadow ?? preset.shadow;
  root.toggleAttribute("data-thick", borderWidth >= 2);
}

let tabChoice: TabStyle = "theme";

/** Gaya tab pilihan user. `theme` memakai gaya dari tema. */
export function applyTabStyle(choice: TabStyle): void {
  tabChoice = choice;
  syncTabs();
}

function syncTabs(): void {
  const root = document.documentElement;
  root.dataset.tabs = tabChoice === "theme" ? root.dataset.themeTabs : tabChoice;
}

export function xtermTheme({ terminal }: Theme): ITheme {
  const [black, red, green, yellow, blue, magenta, cyan, white, ...bright] = terminal.ansi;
  return {
    // Alpha 0: latarnya digambar <main>, supaya opasitasnya bisa diatur tanpa memudarkan teks. Saat opasitasnya 100%,
    // TerminalView membuang alpha ini supaya bisa memakai renderer WebGL.
    background: `${terminal.background}00`,
    foreground: terminal.foreground,
    cursor: terminal.cursor ?? terminal.foreground,
    cursorAccent: terminal.background,
    selectionBackground: terminal.selection,
    black,
    red,
    green,
    yellow,
    blue,
    magenta,
    cyan,
    white,
    brightBlack: bright[0],
    brightRed: bright[1],
    brightGreen: bright[2],
    brightYellow: bright[3],
    brightBlue: bright[4],
    brightMagenta: bright[5],
    brightCyan: bright[6],
    brightWhite: bright[7],
  };
}
