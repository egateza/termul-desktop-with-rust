import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { DEFAULT_LANGUAGE } from "./i18n";
import { loadSettings, type Settings, saveSettings, setBackdrop } from "./ipc";
import { applyTabStyle, applyUiFont } from "./theme";

/** Slider mengirim banyak perubahan; yang disimpan hanya yang terakhir. */
const SAVE_DELAY = 400;

const DEFAULTS: Settings = {
  font: "",
  fontSize: 14,
  uiFont: "",
  uiFontSize: null,
  scrollback: 10_000,
  backdrop: "none",
  opacity: 70,
  language: DEFAULT_LANGUAGE,
  icons: "line",
  collapsedGroups: [],
  disabledHosts: [],
  shortcuts: {},
  disabledShortcuts: [],
  snippetButton: true,
  snippetCorner: "top-right",
  bellSound: true,
  bellShake: true,
  terminalImage: "none",
  terminalImagePath: "",
  terminalImageVisibility: 40,
  terminalImageBlur: 0,
  autoUpdateCheck: true,
  filePanelWidth: 420,
  openWith: "system",
  fileColumns: ["size", "modified", "mode"],
  fileLocalPanel: false,
  sidebarHidden: false,
  tabStyle: "theme",
};

/**
 * Field yang tidak dikirim Rust diisi bawaan. Ini terjadi kalau frontend lebih baru dari binary-nya, misalnya selama
 * `tauri dev` sebelum Rust di-build ulang. Tanpa ini, komponen yang membaca field baru langsung gagal.
 */
export function withDefaults(loaded: Partial<Settings>): Settings {
  return { ...DEFAULTS, ...loaded };
}

export function useSettings(report: (reason: unknown) => void) {
  const [settings, setSettings] = useState(DEFAULTS);
  /** Yang sudah ada di disk. Rust membaca beberapa pengaturan dari sana, misalnya lokasi gambar latar. */
  const [saved, setSaved] = useState(DEFAULTS);
  const [ready, setReady] = useState(false);
  const timer = useRef<number>(undefined);

  useEffect(() => {
    loadSettings()
      .then((loaded) => {
        const complete = withDefaults(loaded);
        setSettings(complete);
        setSaved(complete);
      }, report)
      .finally(() => setReady(true));
  }, [report]);

  const { backdrop, uiFont, uiFontSize } = settings;
  useLayoutEffect(() => applyUiFont(uiFont, uiFontSize), [uiFont, uiFontSize]);
  useLayoutEffect(() => applyTabStyle(settings.tabStyle), [settings.tabStyle]);
  useEffect(() => {
    if (ready) {
      setBackdrop(backdrop).catch(report);
    }
  }, [ready, backdrop, report]);
  // Panel di luar terminal hanya dibuat tembus kalau ada efek latar yang perlu terlihat (styles.css).
  useLayoutEffect(() => {
    document.documentElement.dataset.backdrop = backdrop;
  }, [backdrop]);

  const change = useCallback(
    (update: Partial<Settings>) => {
      const next = { ...settings, ...update };
      setSettings(next);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => saveSettings(next).then((stored) => setSaved(withDefaults(stored)), report), SAVE_DELAY);
    },
    [settings, report],
  );

  return { ready, settings, saved, change };
}
