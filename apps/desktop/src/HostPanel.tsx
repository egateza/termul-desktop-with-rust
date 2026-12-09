import { useState } from "react";
import { foldKey, searchGroups, toggleFold } from "./hosts";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import { ImportButton, type ImportSource } from "./ImportButton";
import { useShortcut, withKey } from "./ShortcutsContext";
import { type Host, type HostGroup, javaFound } from "./ipc";

interface Props {
  groups: HostGroup[];
  onConnect: (host: Host) => void;
  onEdit: (host: Host | null) => void;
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
}

export function HostPanel(props: Props) {
  const { groups, onConnect, onEdit, onSettings } = props;
  const t = useMessages();
  const managerKey = useShortcut("openManager");
  const settingsKey = useShortcut("openSettings");
  const snippetsKey = useShortcut("openSnippets");
  const [query, setQuery] = useState("");
  /** Klik sekali memilih host; klik dua kali atau Enter membuka terminal. */
  const [selected, setSelected] = useState<string | null>(null);
  const found = searchGroups(groups, query);
  // Selama mencari, semua grup dibuka tanpa mengubah yang tersimpan, seperti versi Java.
  const searching = query.trim() !== "";
  const isOpen = (name: string) => searching || !name || !props.collapsed.includes(foldKey(name));
  const hasHosts = groups.some(({ hosts }) => hosts.length > 0);
  const first = found[0]?.hosts[0];

  return (
    <aside className="hosts">
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (query && first) {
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
        <button type="button" className="button primary" onClick={() => onEdit(null)}>
          <Icon name="host-add" />
          {t.common.add}
        </button>
      </form>

      <div className="host-list">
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
                    onKeyDown={(event) => {
                      // Enter pada tombol dihitung klik, yang sekarang hanya memilih.
                      if (event.key === "Enter" && !event.repeat) {
                        event.preventDefault();
                        setSelected(host.id);
                        onConnect(host);
                      }
                    }}
                  >
                    <span className="environment" data-environment={host.environment} />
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
        {found.length === 0 && <p>{hasHosts ? t.panel.noMatch : t.panel.empty}</p>}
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
