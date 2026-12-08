import { useState } from "react";
import { searchGroups } from "./hosts";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import { ImportButtons, type ImportSource } from "./ImportButtons";
import type { Host, HostGroup, VaultStatus } from "./ipc";

interface Props {
  groups: HostGroup[];
  vault: VaultStatus | null;
  onConnect: (host: Host) => void;
  onEdit: (host: Host | null) => void;
  onManage: () => void;
  hasJava: boolean;
  onImport: (source: ImportSource) => void;
  onSettings: () => void;
  logOpen: boolean;
  onLog: () => void;
  onLock: () => void;
  onUnlock: () => void;
}

export function HostPanel(props: Props) {
  const { groups, vault, onConnect, onEdit, onSettings } = props;
  const t = useMessages();
  const [query, setQuery] = useState("");
  const found = searchGroups(groups, query);
  const hasHosts = groups.some(({ hosts }) => hosts.length > 0);
  const first = found[0]?.hosts[0];
  // Dengan "Ingat di PC ini", vault yang terkunci otomatis terbuka lagi sendiri, jadi yang berguna tetap tombol kunci.
  const opensItself = vault?.remembered && !vault.lockedByUser;
  const lockable = vault?.unlocked || opensItself;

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
            {name && <h2>{name.replaceAll("/", " / ")}</h2>}
            <ul>
              {hosts.map((host) => (
                <li key={host.id}>
                  <button
                    type="button"
                    className="host"
                    data-tip={host.notes ?? undefined}
                    onClick={() => onConnect(host)}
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
        {!hasHosts && <ImportButtons hasJava={props.hasJava} onImport={props.onImport} />}
        <button
          type="button"
          className="button manage"
          id="manage"
          data-tip="Ctrl+Shift+H"
          onClick={props.onManage}
        >
          <Icon name="host" />
          {t.panel.manage}
        </button>
        <button
          type="button"
          className="button icon-only"
          id="settings"
          aria-label={t.panel.settings}
          data-tip={t.panel.settings}
          onClick={onSettings}
        >
          <Icon name="settings" />
        </button>
        <button
          type="button"
          className="button icon-only"
          id="log"
          aria-label={t.panel.log}
          data-tip={t.panel.log}
          aria-expanded={props.logOpen}
          onClick={props.onLog}
        >
          <Icon name="file-text" />
        </button>
        {vault?.exists && (
          <button
            type="button"
            className="button icon-only"
            id="vault"
            aria-label={lockable ? t.panel.lockVault : t.panel.unlockVault}
            data-tip={lockable ? t.panel.lockVault : t.panel.unlockVault}
            onClick={lockable ? props.onLock : props.onUnlock}
          >
            {/* Menunjukkan keadaannya sekarang; label menyebut aksinya. */}
            <Icon name={lockable ? "unlock" : "lock"} />
          </button>
        )}
      </div>
    </aside>
  );
}
