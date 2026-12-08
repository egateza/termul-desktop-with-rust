import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { DEFAULT_LANGUAGE } from "./i18n";
import { loadSettings, type Settings, saveSettings, setBackdrop } from "./ipc";
import { applyUiFont } from "./theme";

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
};

export function useSettings(report: (reason: unknown) => void) {
  const [settings, setSettings] = useState(DEFAULTS);
  const [ready, setReady] = useState(false);
  const timer = useRef<number>(undefined);

  useEffect(() => {
    loadSettings()
      .then(setSettings, report)
      .finally(() => setReady(true));
  }, [report]);

  const { backdrop, uiFont, uiFontSize } = settings;
  useLayoutEffect(() => applyUiFont(uiFont, uiFontSize), [uiFont, uiFontSize]);
  useEffect(() => {
    if (ready) {
      setBackdrop(backdrop).catch(report);
    }
  }, [ready, backdrop, report]);

  const change = useCallback(
    (update: Partial<Settings>) => {
      const next = { ...settings, ...update };
      setSettings(next);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => saveSettings(next).catch(report), SAVE_DELAY);
    },
    [settings, report],
  );

  return { ready, settings, change };
}
