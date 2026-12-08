import { useCallback, useEffect, useLayoutEffect, useMemo, useState } from "react";
import {
  duplicateTheme,
  selectTheme,
  setDialogColors,
  setWindowBase,
  type ThemeCatalog,
  type ThemeState,
  themeState,
} from "./ipc";
import { applyTheme, dialogColors, xtermTheme } from "./theme";

/** File yang sedang rusak, misalnya di tengah pengeditan, tetap memakai isi terakhirnya yang valid. */
function keepBroken(previous: ThemeCatalog, next: ThemeCatalog): ThemeCatalog {
  const broken = previous.themes.filter(
    (old) => old.custom && next.problems.some(({ file }) => file === `${old.id}.json`),
  );
  const ids = new Set(broken.map(({ id }) => id));
  return { ...next, themes: [...next.themes.filter(({ id }) => !ids.has(id)), ...broken] };
}

/** Tema aktif beserta daftarnya. `terminal` bernilai null sampai tema selesai dimuat. */
export function useThemes(report: (reason: unknown) => void) {
  const [state, setState] = useState<ThemeState | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    themeState((catalog) =>
      setState(
        (current) =>
          current && { ...current, catalog: keepBroken(current.catalog, catalog) },
      ),
    ).then(setState, (reason) => {
      setFailed(true);
      report(reason);
    });
  }, [report]);

  const themes = state?.catalog.themes;
  const theme =
    themes?.find(({ id }) => id === state?.selected) ??
    themes?.find(({ id }) => id === state?.defaultId);

  useLayoutEffect(() => {
    if (theme) {
      applyTheme(theme);
    }
  }, [theme]);

  useEffect(() => {
    if (theme) {
      setDialogColors(dialogColors(theme)).catch(report);
    }
  }, [theme, report]);

  const base = theme?.base;
  useEffect(() => {
    if (base) {
      setWindowBase(base).catch(report);
    }
  }, [base, report]);

  const select = useCallback(
    (id: string) => {
      setState((current) => (current ? { ...current, selected: id } : current));
      selectTheme(id).catch(report);
    },
    [report],
  );

  /** Menyalin tema aktif, memilih salinannya, dan mengembalikan lokasi filenya. */
  const activeId = theme?.id;
  const duplicate = useCallback(async () => {
    if (!activeId) {
      return null;
    }
    const { id, path, catalog } = await duplicateTheme(activeId);
    setState((current) => (current ? { ...current, catalog, selected: id } : current));
    await selectTheme(id);
    return path;
  }, [activeId]);

  return {
    /** Window baru ditampilkan setelah ini true, supaya tidak berkedip dengan warna tema lain. */
    ready: failed || theme !== undefined,
    theme,
    themes: themes ?? [],
    problems: state?.catalog.problems ?? [],
    terminal: useMemo(() => (theme ? xtermTheme(theme) : undefined), [theme]),
    select,
    duplicate,
  };
}
