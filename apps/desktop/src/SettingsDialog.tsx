import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { closeOnEscape } from "./dialogs";
import { EditorsDialog } from "./EditorsDialog";
import { forgetFileIcons } from "./fileIcons";
import { FontField } from "./FontField";
import { ICON_PACKS, Icon, type IconName, type IconPack } from "./icons";
import { LANGUAGES, useMessages } from "./i18n";
import {
  type Backdrop,
  type EditorList,
  listEditors,
  pickTerminalImage,
  type ProgramDefault,
  programDefaults,
  removeProgramDefault,
  type TerminalImageKind,
  TAB_STYLES,
  type TabStyle,
  type Font,
  listFonts,
  type Settings,
  type Theme,
  type ValidationHook,
  type VaultStatus,
  openConfigFolder,
  validationHooks,
} from "./ipc";
import { KnownHostsDialog } from "./KnownHostsDialog";
import { NumberField } from "./NumberField";
import { matchesWords } from "./search";
import { ShortcutRecorder } from "./ShortcutRecorder";
import { useShortcut } from "./ShortcutsContext";
import { GLOBAL_ACTIONS, resolveShortcuts, TERMINAL_ACTIONS, withDisabled } from "./shortcuts";
import { useSymbolFont } from "./symbolFont";
import { cssFont, terminalFontFamily, themeFont } from "./theme";
import type { Updates } from "./useUpdates";

/** Huruf yang sering tertukar, simbol yang sering dipakai di shell, dan garis kotak. */
const TERMINAL_SAMPLE = "dev@server:~$ ls -la /srv  0O 1lI {}[]|<> -> ─┼─";

const IMAGE_KINDS: TerminalImageKind[] = ["none", "file", "wallpaper"];

const BACKDROPS: Backdrop[] = ["none", "blur", "acrylic", "mica"];
const UI_FONT_SIZES = [11, 12, 13, 14, 15, 16, 17, 18];
/** Ikut dibundel, jadi bisa dipakai walaupun tidak terpasang. */
const BUNDLED_FONT = "IBM Plex Sans";

/**
 * Kategori di kiri dialog. Pengaturan baru masuk ke salah satunya sebagai baris `Row`; kategori baru cukup ditambah di
 * sini, di `t.settings.sections`, dan di `switch` pada `SettingsDialog`.
 */
const SECTIONS = [
  { id: "appearance", icon: "display-settings" },
  { id: "terminal", icon: "terminal" },
  { id: "shortcuts", icon: "keyboard" },
  { id: "security", icon: "lock" },
  { id: "general", icon: "settings" },
  { id: "about", icon: "info" },
] as const satisfies readonly { id: string; icon: IconName }[];

type SectionId = (typeof SECTIONS)[number]["id"];

interface Props {
  theme: Theme | undefined;
  themes: Theme[];
  onTheme: (id: string) => void;
  onCopyTheme: () => void;
  settings: Settings;
  onSettings: (change: Partial<Settings>) => void;
  vault: VaultStatus | null;
  onRemember: (remember: boolean) => void;
  onLock: () => void;
  onUnlock: () => void;
  updates: Updates;
  onShowUpdate: () => void;
  onWhatsNew: () => void;
  onError: (reason: unknown) => void;
  onClose: () => void;
}

interface RowProps {
  title: string;
  hint?: string;
  /** Contoh hasilnya, selebar baris di bawah kontrol. */
  preview?: ReactNode;
  children: ReactNode;
}

/** Satu pengaturan: judul dan penjelasannya di kiri, kontrolnya di kanan. */
function Row({ title, hint, preview, children }: RowProps) {
  return (
    <label className="setting">
      <span className="setting-text">
        <span>{title}</span>
        {hint && <small>{hint}</small>}
      </span>
      <span className="setting-control">{children}</span>
      {preview && (
        <span className="setting-preview" aria-hidden="true">
          {preview}
        </span>
      )}
    </label>
  );
}

/** Pengaturan aplikasi. Setiap perubahan langsung dipakai dan disimpan, jadi tidak ada tombol Simpan. */
export function SettingsDialog(props: Props) {
  const { theme, themes, settings, vault, onSettings, onError } = props;
  const t = useMessages();
  const symbols = useSymbolFont();
  const dialog = useRef<HTMLDialogElement>(null);
  const heading = useId();
  const settingsKey = useShortcut("openSettings");
  const [section, setSection] = useState<SectionId>("appearance");
  const [shortcutQuery, setShortcutQuery] = useState("");
  const [knownHostsOpen, setKnownHostsOpen] = useState(false);
  const [fonts, setFonts] = useState<Font[] | null>(null);
  const [editors, setEditors] = useState<EditorList | null>(null);
  const [editorsOpen, setEditorsOpen] = useState(false);
  const [programs, setPrograms] = useState<ProgramDefault[]>([]);
  const [hooks, setHooks] = useState<ValidationHook[] | null>(null);
  useEffect(() => {
    validationHooks().then(setHooks, onError);
  }, [onError]);
  useEffect(() => {
    programDefaults().then(setPrograms, onError);
  }, [onError]);
  useEffect(() => {
    listEditors().then(setEditors, onError);
  }, [onError]);

  useEffect(() => {
    dialog.current?.showModal();
    // Bawaan browser memfokuskan tombol tutup, sehingga ring fokus dan tooltipnya langsung tampil.
    dialog.current?.querySelector<HTMLElement>("nav [aria-current]")?.focus();
  }, []);
  useEffect(() => {
    listFonts().then(setFonts, onError);
  }, [onError]);

  const names = new Set((fonts ?? []).map(({ name }) => name)).add(BUNDLED_FONT);
  const installed = fonts && names;
  const escape = closeOnEscape(() => dialog.current?.close());

  const appearance = (
    <>
      <Row title={t.settings.theme} hint={t.settings.themeHint}>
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
        <button type="button" id="copy-theme" className="button" onClick={props.onCopyTheme}>
          <Icon name="copy" />
          {t.settings.copyTheme}
        </button>
      </Row>
      <Row title={t.settings.icons} hint={t.settings.iconsHint}>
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
      </Row>
      <Row title={t.settings.tabStyle} hint={t.settings.tabStyleHint}>
        <select
          id="tab-style"
          className="field"
          value={settings.tabStyle}
          onChange={(event) => onSettings({ tabStyle: event.target.value as TabStyle })}
        >
          {TAB_STYLES.map((style) => (
            <option key={style} value={style}>
              {t.settings.tabStyles[style]}
            </option>
          ))}
        </select>
      </Row>
      <Row
        title={t.settings.uiFont}
        hint={t.settings.uiFontHint}
        preview={
          <span
            style={{
              fontFamily: settings.uiFont ? `${cssFont(settings.uiFont)}, var(--font)` : "var(--font)",
              fontSize: settings.uiFontSize ?? undefined,
            }}
          >
            {t.settings.uiFontSample}
          </span>
        }
      >
        <FontField
          id="ui-font"
          fallback={t.settings.followTheme(theme && themeFont(theme))}
          installed={installed}
          choices={[...names].sort((a, b) => a.localeCompare(b))}
          value={settings.uiFont}
          onChange={(uiFont) => onSettings({ uiFont })}
        />
      </Row>
      <Row title={t.settings.uiFontSize}>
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
      </Row>
      <Row title={t.settings.backdrop} hint={t.settings.backdropHint}>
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
      </Row>
    </>
  );

  const terminal = (
    <>
      <Row
        title={t.settings.font}
        hint={t.settings.fontHint}
        preview={
          <code
            className="terminal-sample"
            style={{ fontFamily: terminalFontFamily(settings.font, symbols), fontSize: settings.fontSize }}
          >
            {TERMINAL_SAMPLE}
          </code>
        }
      >
        <FontField
          id="font"
          fallback={t.settings.defaultFont("Cascadia Mono")}
          installed={installed}
          choices={(fonts ?? []).filter(({ monospace }) => monospace).map(({ name }) => name)}
          value={settings.font}
          onChange={(font) => onSettings({ font })}
        />
      </Row>
      <Row title={t.settings.fontSize}>
        <NumberField
          id="font-size"
          min={8}
          max={32}
          value={settings.fontSize}
          onChange={(fontSize) => onSettings({ fontSize })}
        />
      </Row>
      <Row title={t.settings.opacity} hint={t.settings.opacityHint}>
        <input
          id="opacity"
          type="range"
          min={0}
          max={100}
          value={settings.opacity}
          onChange={(event) => onSettings({ opacity: Number(event.target.value) })}
        />
        <output htmlFor="opacity">{settings.opacity}%</output>
      </Row>
      <Row title={t.settings.image} hint={t.settings.imageHint}>
        <select
          id="terminal-image"
          className="field"
          value={settings.terminalImage}
          onChange={(event) => onSettings({ terminalImage: event.target.value as TerminalImageKind })}
        >
          {IMAGE_KINDS.map((kind) => (
            <option key={kind} value={kind}>
              {t.settings.imageKinds[kind]}
            </option>
          ))}
        </select>
      </Row>
      {settings.terminalImage === "file" && (
        <Row title={t.settings.imageFile} hint={settings.terminalImagePath || t.settings.imageNone}>
          <button
            type="button"
            id="pick-image"
            className="button"
            onClick={() => {
              pickTerminalImage().then(
                (path) => path && onSettings({ terminalImagePath: path }),
                onError,
              );
            }}
          >
            <Icon name="folder-open" />
            {t.settings.imagePick}
          </button>
        </Row>
      )}
      {settings.terminalImage !== "none" && (
        <>
          <Row title={t.settings.imageVisibility} hint={t.settings.imageVisibilityHint}>
            <input
              id="image-visibility"
              type="range"
              min={0}
              max={100}
              value={settings.terminalImageVisibility}
              onChange={(event) => onSettings({ terminalImageVisibility: Number(event.target.value) })}
            />
            <output htmlFor="image-visibility">{settings.terminalImageVisibility}%</output>
          </Row>
          <Row title={t.settings.imageBlur}>
            <input
              id="image-blur"
              type="range"
              min={0}
              max={100}
              value={settings.terminalImageBlur}
              onChange={(event) => onSettings({ terminalImageBlur: Number(event.target.value) })}
            />
            <output htmlFor="image-blur">{settings.terminalImageBlur}%</output>
          </Row>
        </>
      )}
      <Row title={t.settings.scrollback} hint={t.settings.scrollbackHint}>
        <NumberField
          id="scrollback"
          min={100}
          max={100_000}
          value={settings.scrollback}
          onChange={(scrollback) => onSettings({ scrollback })}
        />
      </Row>
      <Row title={t.settings.bellSound} hint={t.settings.bellSoundHint}>
        <input
          id="bell-sound"
          type="checkbox"
          checked={settings.bellSound}
          onChange={(event) => onSettings({ bellSound: event.target.checked })}
        />
      </Row>
      <Row title={t.settings.bellShake} hint={t.settings.bellShakeHint}>
        <input
          id="bell-shake"
          type="checkbox"
          checked={settings.bellShake}
          onChange={(event) => onSettings({ bellShake: event.target.checked })}
        />
      </Row>
      <Row title={t.settings.snippetButton} hint={t.settings.snippetButtonHint}>
        <input
          id="snippet-button"
          type="checkbox"
          checked={settings.snippetButton}
          onChange={(event) => onSettings({ snippetButton: event.target.checked })}
        />
      </Row>
    </>
  );

  // Dengan "Ingat di PC ini", vault yang terkunci otomatis terbuka lagi sendiri, jadi yang berguna tetap tombol kunci.
  const opensItself = vault?.remembered && !vault.lockedByUser;
  const lockable = vault?.unlocked || opensItself;
  const vaultState = vault?.unlocked ? "unlocked" : opensItself ? "opensItself" : "locked";

  const security = (
    <>
      {vault?.exists && (
        <Row title={t.settings.vault} hint={t.settings.vaultStates[vaultState]}>
          <button type="button" id="vault" className="button" onClick={lockable ? props.onLock : props.onUnlock}>
            {/* Ikon menunjukkan keadaannya sekarang; label menyebut aksinya. */}
            <Icon name={lockable ? "unlock" : "lock"} />
            {lockable ? t.settings.lockVault : t.settings.unlockVault}
          </button>
        </Row>
      )}
      {vault?.canRemember && (
        <Row title={t.settings.remember} hint={vault.exists ? t.settings.rememberHint : t.settings.noVault}>
          <input
            id="remember"
            type="checkbox"
            checked={vault.remembered}
            disabled={!vault.exists}
            onChange={(event) => props.onRemember(event.target.checked)}
          />
        </Row>
      )}
      <Row title={t.settings.hooks} hint={t.settings.hooksHint}>
        <span className="validation-hooks">
          {hooks && hooks.length === 0 && <span className="muted">{t.settings.hooksEmpty}</span>}
          {hooks?.map(({ pattern, command }) => (
            <code key={pattern}>
              {pattern} → {command}
            </code>
          ))}
          <button type="button" className="button" onClick={() => void openConfigFolder().catch(onError)}>
            <Icon name="folder-open" />
            {t.settings.openConfig}
          </button>
        </span>
      </Row>
      <Row title={t.knownHosts.title} hint={t.knownHosts.hint}>
        <button type="button" id="known-hosts" className="button" onClick={() => setKnownHostsOpen(true)}>
          <Icon name="fingerprint" />
          {t.knownHosts.manage}
        </button>
      </Row>
    </>
  );

  const general = (
    <>
    <Row title={t.settings.openWith} hint={t.settings.openWithHint}>
      <select
        id="open-with"
        className="field"
        value={settings.openWith}
        onChange={(event) => onSettings({ openWith: event.target.value === "editor" ? "editor" : "system" })}
      >
        <option value="system">{t.settings.openWithSystem}</option>
        <option value="editor">{t.settings.openWithEditor}</option>
      </select>
    </Row>
    <Row
      title={t.settings.editor}
      hint={editors ? t.settings.editorHint(editors.editors.map(({ name }) => name), editors.found) : undefined}
    >
      <button type="button" id="editor" className="button" onClick={() => setEditorsOpen(true)}>
        <Icon name="edit" />
        {t.settings.editorManage}
      </button>
    </Row>
    <Row title={t.settings.programs} hint={programs.length > 0 ? t.settings.programsHint : t.settings.programsEmpty}>
      {programs.length > 0 && (
        <ul className="program-defaults">
          {programs.map(({ extension, label }) => (
            <li key={extension}>
              <span>
                {extension ? `.${extension}` : t.settings.noExtension} → {label}
              </span>
              <button
                type="button"
                className="plain"
                aria-label={t.settings.programRemove(extension)}
                data-tip={t.settings.programRemove(extension)}
                onClick={() =>
                  removeProgramDefault(extension).then((next) => {
                    setPrograms(next);
                    forgetFileIcons();
                  }, onError)
                }
              >
                <Icon name="close" size={14} />
              </button>
            </li>
          ))}
        </ul>
      )}
    </Row>
    <Row title={t.settings.language} hint={t.settings.languageHint}>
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
    </Row>
    </>
  );

  const { version, releases, checking, problem } = props.updates;
  const [newest] = releases ?? [];
  const updateState = () => {
    if (checking) {
      return t.updates.checking;
    }
    if (problem) {
      return problem;
    }
    if (!releases) {
      return t.updates.notChecked;
    }
    return newest ? t.updates.available(newest.version) : t.updates.latest;
  };
  const about = (
    <>
      <Row title={t.updates.version(version)} hint={updateState()}>
        {newest && !checking ? (
          <button type="button" id="show-update" className="button primary" onClick={props.onShowUpdate}>
            <Icon name="download" />
            {t.updates.show}
          </button>
        ) : (
          <button
            type="button"
            id="check-update"
            className="button"
            disabled={checking}
            onClick={props.updates.check}
          >
            <Icon name="refresh" />
            {t.updates.check}
          </button>
        )}
      </Row>
      <Row title={t.updates.auto} hint={t.updates.autoHint}>
        <input
          id="auto-update"
          type="checkbox"
          checked={settings.autoUpdateCheck}
          onChange={(event) => onSettings({ autoUpdateCheck: event.target.checked })}
        />
      </Row>
      <Row title={t.updates.whatsNew} hint={t.updates.whatsNewHint}>
        <button type="button" id="whats-new" className="button" onClick={props.onWhatsNew}>
          <Icon name="history" />
          {t.updates.showWhatsNew}
        </button>
      </Row>
    </>
  );

  // Termasuk yang dinonaktifkan: kombinasinya tetap ditampilkan, dan tidak boleh dipakai aksi lain supaya tidak bentrok
  // saat diaktifkan lagi.
  const bindings = resolveShortcuts(settings.shortcuts);
  // Cari di nama aksi dan kombinasinya, jadi "ctrl k" juga menemukan shortcut yang memakai Ctrl+K.
  const shortcutGroups = [
    { title: t.shortcuts.global, actions: GLOBAL_ACTIONS },
    { title: t.shortcuts.terminal, actions: TERMINAL_ACTIONS },
  ]
    .map(({ title, actions }) => ({
      title,
      actions: actions.filter((action) =>
        matchesWords([t.shortcuts.actions[action], bindings[action]], shortcutQuery.trim()),
      ),
    }))
    .filter(({ actions }) => actions.length > 0);
  const shortcuts = (
    <>
      <p className="muted settings-intro">{t.shortcuts.hint}</p>
      <input
        className="field shortcut-search"
        type="search"
        placeholder={t.shortcuts.search}
        aria-label={t.shortcuts.search}
        spellCheck={false}
        value={shortcutQuery}
        onChange={(event) => setShortcutQuery(event.target.value)}
      />
      {shortcutGroups.length === 0 && <p className="muted">{t.shortcuts.noMatch}</p>}
      {shortcutGroups.map(({ title, actions }) => (
        <div key={title} className="settings-group">
          <h3>{title}</h3>
          {actions.map((action) => (
            <Row key={action} title={t.shortcuts.actions[action]}>
              <ShortcutRecorder
                action={action}
                label={t.shortcuts.actions[action]}
                bindings={bindings}
                custom={settings.shortcuts}
                disabled={settings.disabledShortcuts.includes(action)}
                onChange={(shortcuts) => onSettings({ shortcuts })}
                onDisabled={(off) =>
                  onSettings({ disabledShortcuts: withDisabled(settings.disabledShortcuts, action, off) })
                }
              />
            </Row>
          ))}
        </div>
      ))}
    </>
  );

  const content = { appearance, terminal, shortcuts, security, general, about }[section];

  return (
    <dialog
      ref={dialog}
      className="modal settings"
      aria-label={t.settings.title}
      {...escape}
      onClose={props.onClose}
    >
      <header>
        <h1>{t.settings.title}</h1>
        <span className="muted">{settingsKey}</span>
        <button
          type="button"
          className="plain close"
          aria-label={t.settings.close}
          data-tip={t.settings.close}
          onClick={() => dialog.current?.close()}
        >
          <Icon name="close" />
        </button>
      </header>
      <div className="settings-body">
        <nav aria-label={t.settings.title}>
          <div className="nav-items">
            {SECTIONS.map(({ id, icon }) => (
              <button
                key={id}
                type="button"
                data-section={id}
                aria-current={id === section ? "page" : undefined}
                onClick={() => setSection(id)}
              >
                <Icon name={icon} />
                <span>{t.settings.sections[id]}</span>
              </button>
            ))}
          </div>
        </nav>
        <section className="settings-page" aria-labelledby={heading}>
          <h2 id={heading}>{t.settings.sections[section]}</h2>
          {content}
          <p className="muted settings-saved">{t.settings.saved}</p>
        </section>
      </div>
      {knownHostsOpen && <KnownHostsDialog host={null} onClose={() => setKnownHostsOpen(false)} />}
      {editorsOpen && <EditorsDialog onSaved={setEditors} onClose={() => setEditorsOpen(false)} />}
    </dialog>
  );
}
