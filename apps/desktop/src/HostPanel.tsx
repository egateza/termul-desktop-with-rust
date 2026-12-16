import { type KeyboardEvent, type MouseEvent, useState } from "react";
import { enabledGroups, foldKey, searchGroups, shellKey, toggleFold } from "./hosts";
import { useMessages } from "./i18n";
import { HostIcon } from "./HostIcon";
import { Icon } from "./icons";
import { ImportButton, type ImportSource } from "./ImportButton";
import { Menu } from "./Menu";
import { useShortcut, withKey } from "./ShortcutsContext";
import { type Host, type HostGroup, javaFound, type ShellChoice } from "./ipc";

/** Yang diklik kanan di panel host; `empty` adalah ruang kosong di bawah daftar. */
export type PanelTarget =
  | { kind: "host"; host: Host }
  | { kind: "group"; name: string }
  | { kind: "shell"; shell: ShellChoice }
  | { kind: "empty" };

/** Kunci lipatan bagian terminal lokal; grup host memakai awalan `group:` (lihat `foldKey`). */
const LOCAL_FOLD = "local";

interface Props {
  groups: HostGroup[];
  onConnect: (host: Host) => void;
  /** Shell yang terpasang, untuk bagian Terminal lokal. */
  shells: readonly ShellChoice[];
  onOpenShell: (shell: ShellChoice) => void;
  onEdit: (host: Host | null) => void;
  /** Menyambung tanpa menyimpan profil. */
  onQuickConnect: () => void;
  onManage: () => void;
  onImport: (source: ImportSource) => void;
  onError: (reason: unknown) => void;
  onSettings: () => void;
  logOpen: boolean;
  onLog: () => void;
  onSnippets: () => void;
  /** Grup yang ditutup; disimpan di pengaturan. */
  collapsed: readonly string[];
  onCollapsed: (collapsed: string[]) => void;
  /** Host dan shell yang dinonaktifkan di Kelola host; tidak ditampilkan di sini. */
  disabled: readonly string[];
  /** Klik kanan; menunya digambar App (lihat `HostPanelMenu`). */
  onMenu: (target: PanelTarget, at: { x: number; y: number }) => void;
}

export function HostPanel(props: Props) {
  const { onConnect, onOpenShell, onEdit, onSettings } = props;
  const groups = enabledGroups(props.groups, props.disabled);
  const t = useMessages();
  const managerKey = useShortcut("openManager");
  const settingsKey = useShortcut("openSettings");
  const snippetsKey = useShortcut("openSnippets");
  const [query, setQuery] = useState("");
  /** Klik sekali memilih host atau shell; klik dua kali atau Enter membuka terminal. */
  const [selected, setSelected] = useState<string | null>(null);
  const [addMenu, setAddMenu] = useState<{ x: number; y: number } | null>(null);
  const found = searchGroups(groups, query);
  const needle = query.trim().toLowerCase();
  const shells = props.shells.filter(
    (shell) =>
      !props.disabled.includes(shellKey(shell.key)) &&
      (!needle || shell.name.toLowerCase().includes(needle) || shell.program.toLowerCase().includes(needle)),
  );
  // Selama mencari, semua grup dibuka tanpa mengubah yang tersimpan, seperti versi Java.
  const searching = query.trim() !== "";
  const shellsOpen = searching || !props.collapsed.includes(LOCAL_FOLD);
  const isOpen = (name: string) => searching || !name || !props.collapsed.includes(foldKey(name));
  const hasHosts = groups.some(({ hosts }) => hosts.length > 0);
  const allDisabled = !hasHosts && props.groups.some(({ hosts }) => hosts.length > 0);
  const first = found[0]?.hosts[0];
  /** Klik kanan juga memilih barisnya, seperti versi Java, supaya jelas menunya untuk yang mana. */
  const menu = (target: PanelTarget, key?: string) => (event: MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
    if (key) {
      setSelected(key);
    }
    props.onMenu(target, { x: event.clientX, y: event.clientY });
  };
  /** Enter pada tombol dihitung klik, yang hanya memilih; Enter di sini yang membuka terminal. */
  const openOnEnter = (key: string, open: () => void) => (event: KeyboardEvent<HTMLButtonElement>) => {
    if (event.key === "Enter" && !event.repeat) {
      event.preventDefault();
      setSelected(key);
      open();
    }
  };

  return (
    <aside className="hosts">
      <form
        onSubmit={(event) => {
          event.preventDefault();
          // Yang paling atas di daftar: terminal lokal, lalu host.
          if (query && shells[0]) {
            onOpenShell(shells[0]);
            setQuery("");
          } else if (query && first) {
            onConnect(first);
            setQuery("");
          }
        }}
      >
        <input
          className="field"
          type="search"
          placeholder={t.panel.search}
          aria-label={t.panel.search}
          spellCheck={false}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        <button
          type="button"
          className="button primary"
          aria-haspopup="menu"
          aria-expanded={addMenu !== null}
          onClick={(event) => {
            const { left, bottom } = event.currentTarget.getBoundingClientRect();
            setAddMenu({ x: left, y: bottom + 4 });
          }}
        >
          <Icon name="host-add" />
          {t.common.add}
        </button>
      </form>
      {addMenu && (
        <Menu
          label={t.panel.addMenu}
          at={addMenu}
          groups={[
            [
              { icon: "host-add", label: t.panel.newHost, run: () => onEdit(null) },
              { icon: "connect", label: t.panel.quickConnect, run: props.onQuickConnect },
            ],
          ]}
          onClose={() => setAddMenu(null)}
        />
      )}

      <div className="host-list" onContextMenu={menu({ kind: "empty" })}>
        {shells.length > 0 && (
          <section>
            <h2>
              <button
                type="button"
                className="group-toggle"
                aria-expanded={shellsOpen}
                disabled={searching}
                onClick={() => props.onCollapsed(toggleFold(props.collapsed, LOCAL_FOLD))}
              >
                <Icon name="chevron-down" size={14} className={shellsOpen ? undefined : "folded"} />
                <span>{t.panel.localTerminals}</span>
                {!shellsOpen && <span className="group-count">{shells.length}</span>}
              </button>
            </h2>
            <ul hidden={!shellsOpen}>
              {shells.map((shell) => {
                const key = shellKey(shell.key);
                return (
                  <li key={key}>
                    <button
                      type="button"
                      className="host"
                      aria-current={key === selected || undefined}
                      onClick={() => setSelected(key)}
                      onDoubleClick={() => onOpenShell(shell)}
                      onContextMenu={menu({ kind: "shell", shell }, key)}
                      onKeyDown={openOnEnter(key, () => onOpenShell(shell))}
                    >
                      <Icon name="terminal" className="shell-icon" />
                      <span className="host-name">{shell.name}</span>
                      <span className="host-address">{shell.program}</span>
                    </button>
                  </li>
                );
              })}
            </ul>
          </section>
        )}
        {found.map(({ name, hosts }) => (
          <section key={name}>
            {name && (
              <h2>
                <button
                  type="button"
                  className="group-toggle"
                  aria-expanded={isOpen(name)}
                  disabled={searching}
                  onClick={() => props.onCollapsed(toggleFold(props.collapsed, foldKey(name)))}
                  onContextMenu={menu({ kind: "group", name })}
                >
                  <Icon name="chevron-down" size={14} className={isOpen(name) ? undefined : "folded"} />
                  <span>{name.replaceAll("/", " / ")}</span>
                  {!isOpen(name) && <span className="group-count">{hosts.length}</span>}
                </button>
              </h2>
            )}
            <ul hidden={!isOpen(name)}>
              {hosts.map((host) => (
                <li key={host.id}>
                  <button
                    type="button"
                    className="host"
                    aria-current={host.id === selected || undefined}
                    data-tip={host.notes ?? undefined}
                    onClick={() => setSelected(host.id)}
                    onDoubleClick={() => onConnect(host)}
                    onContextMenu={menu({ kind: "host", host }, host.id)}
                    onKeyDown={openOnEnter(host.id, () => onConnect(host))}
                  >
                    <HostIcon host={host} />
                    <span className="host-name">{host.name}</span>
                    <span className="host-address">
                      {host.username}@{host.host}
                    </span>
                  </button>
                  <button
                    type="button"
                    className="host-edit"
                    aria-label={t.panel.editHost(host.name)}
                    data-tip={t.common.edit}
                    onClick={() => onEdit(host)}
                  >
                    <Icon name="edit" />
                  </button>
                </li>
              ))}
            </ul>
          </section>
        ))}
        {found.length === 0 && <p>{hasHosts ? t.panel.noMatch : allDisabled ? t.panel.allDisabled : t.panel.empty}</p>}
      </div>

      <div className="hosts-actions">
        {/* Yang paling sering dipakai di baris pertama, sisanya di bawahnya. */}
        <div className="hosts-actions-row">
          <button
            type="button"
            className="button manage"
            id="manage"
            data-tip={withKey(t.panel.manage, managerKey)}
            onClick={props.onManage}
          >
            <Icon name="host" />
            {t.panel.manage}
          </button>
          <button
            type="button"
            className="button"
            id="settings"
            data-tip={withKey(t.panel.settings, settingsKey)}
            onClick={onSettings}
          >
            <Icon name="settings" />
            {t.panel.settings}
          </button>
        </div>
        <div className="hosts-actions-row">
          {!hasHosts && (
            <ImportButton
              texts={t.import}
              javaFound={javaFound}
              onImport={props.onImport}
              onError={props.onError}
            />
          )}
          <button
            type="button"
            className="button"
            id="log"
            data-tip={t.panel.log}
            aria-expanded={props.logOpen}
            onClick={props.onLog}
          >
            <Icon name="file-text" />
            {t.panel.log}
          </button>
          <button
            type="button"
            className="button"
            id="snippets"
            data-tip={withKey(t.snippets.manage, snippetsKey)}
            onClick={props.onSnippets}
          >
            <Icon name="snippet" />
            {t.panel.snippets}
          </button>
        </div>
      </div>
    </aside>
  );
}
