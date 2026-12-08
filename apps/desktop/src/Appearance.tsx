import { useEffect, useState } from "react";
import { FontField } from "./FontField";
import { ICON_PACKS, Icon, type IconPack } from "./icons";
import { LANGUAGES, useMessages } from "./i18n";
import {
  type Backdrop,
  type Font,
  listFonts,
  type Settings,
  type Theme,
  type VaultStatus,
} from "./ipc";
import { NumberField } from "./NumberField";
import { themeFont } from "./theme";

const BACKDROPS: Backdrop[] = ["none", "blur", "acrylic", "mica"];
const UI_FONT_SIZES = [11, 12, 13, 14, 15, 16, 17, 18];
/** Ikut dibundel, jadi bisa dipakai walaupun tidak terpasang. */
const BUNDLED_FONT = "IBM Plex Sans";

interface Props {
  theme: Theme | undefined;
  themes: Theme[];
  onTheme: (id: string) => void;
  onCopyTheme: () => void;
  settings: Settings;
  onSettings: (change: Partial<Settings>) => void;
  vault: VaultStatus | null;
  onRemember: (remember: boolean) => void;
  onError: (reason: unknown) => void;
}

export function Appearance(props: Props) {
  const { theme, themes, settings, vault, onSettings, onError } = props;
  const t = useMessages();
  const [fonts, setFonts] = useState<Font[] | null>(null);
  useEffect(() => {
    listFonts().then(setFonts, onError);
  }, [onError]);

  const names = new Set((fonts ?? []).map(({ name }) => name)).add(BUNDLED_FONT);
  const installed = fonts && names;
  return (
    <section className="toolbar">
      <label>
        {t.settings.language}
        <select
          id="language"
          className="field"
          value={settings.language}
          onChange={(event) => onSettings({ language: event.target.value })}
        >
          {LANGUAGES.map(({ tag, name }) => (
            <option key={tag} value={tag}>
              {name}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t.settings.theme}
        <select
          id="theme"
          className="field"
          value={theme?.id ?? ""}
          onChange={(event) => props.onTheme(event.target.value)}
        >
          {[true, false].map((custom) => {
            const group = themes.filter((item) => item.custom === custom);
            return (
              group.length > 0 && (
                <optgroup key={String(custom)} label={custom ? t.settings.myThemes : t.settings.builtIn}>
                  {group.map(({ id, name }) => (
                    <option key={id} value={id}>
                      {name}
                    </option>
                  ))}
                </optgroup>
              )
            );
          })}
        </select>
      </label>
      <button type="button" id="copy-theme" className="button" onClick={props.onCopyTheme}>
        <Icon name="copy" />
        {t.settings.copyTheme}
      </button>
      <label>
        {t.settings.icons}
        <select
          id="icons"
          className="field"
          value={settings.icons}
          onChange={(event) => onSettings({ icons: event.target.value as IconPack })}
        >
          {ICON_PACKS.map(({ id, name }) => (
            <option key={id} value={id}>
              {name}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t.settings.backdrop}
        <select
          id="backdrop"
          className="field"
          value={settings.backdrop}
          onChange={(event) => onSettings({ backdrop: event.target.value as Backdrop })}
        >
          {BACKDROPS.map((backdrop) => (
            <option key={backdrop} value={backdrop}>
              {t.settings.backdrops[backdrop]}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t.settings.opacity}
        <input
          id="opacity"
          type="range"
          min={0}
          max={100}
          value={settings.opacity}
          onChange={(event) => onSettings({ opacity: Number(event.target.value) })}
        />
        {settings.opacity}%
      </label>
      <FontField
        id="ui-font"
        label={t.settings.uiFont}
        fallback={t.settings.followTheme(theme && themeFont(theme))}
        installed={installed}
        choices={[...names].sort((a, b) => a.localeCompare(b))}
        value={settings.uiFont}
        onChange={(uiFont) => onSettings({ uiFont })}
      />
      <label>
        {t.settings.fontSize}
        <select
          id="ui-font-size"
          className="field"
          value={settings.uiFontSize ?? ""}
          onChange={({ target }) =>
            onSettings({ uiFontSize: target.value ? Number(target.value) : null })
          }
        >
          <option value="">{t.settings.followTheme()}</option>
          {UI_FONT_SIZES.map((size) => (
            <option key={size} value={size}>
              {size}
            </option>
          ))}
        </select>
      </label>
      <FontField
        id="font"
        label={t.settings.font}
        fallback={t.settings.defaultFont("Cascadia Mono")}
        installed={installed}
        choices={(fonts ?? []).filter(({ monospace }) => monospace).map(({ name }) => name)}
        value={settings.font}
        onChange={(font) => onSettings({ font })}
      />
      <NumberField
        id="font-size"
        label={t.settings.fontSize}
        min={8}
        max={32}
        value={settings.fontSize}
        onChange={(fontSize) => onSettings({ fontSize })}
      />
      <NumberField
        id="scrollback"
        label={t.settings.scrollback}
        min={100}
        max={100_000}
        value={settings.scrollback}
        onChange={(scrollback) => onSettings({ scrollback })}
      />
      {vault?.canRemember && (
        <label data-tip={t.settings.rememberHint}>
          <input
            id="remember"
            type="checkbox"
            checked={vault.remembered}
            disabled={!vault.exists}
            onChange={(event) => props.onRemember(event.target.checked)}
          />
          {t.settings.remember}
        </label>
      )}
    </section>
  );
}
