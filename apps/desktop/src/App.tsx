import { type CSSProperties, useCallback, useEffect, useRef, useState } from "react";
import { Appearance } from "./Appearance";
import { HostForm } from "./HostForm";
import { HostPanel } from "./HostPanel";
import {
  type Backdrop,
  deleteHost,
  type Host,
  type HostGroup,
  type ImportResult,
  importHosts,
  importVault,
  listHosts,
  type MaxButtonLook,
  saveHost,
  sshSession,
  type TerminalSession,
  type VaultImport,
  windowReady,
} from "./ipc";
import { TerminalView } from "./TerminalView";
import { TitleBar } from "./TitleBar";
import { useThemes } from "./useThemes";

interface Tab {
  id: number;
  label: string;
  environment: Host["environment"];
  session: TerminalSession;
}

function describeImport({ hosts, keysAdded, keysSkipped }: ImportResult): string {
  const parts = [`${hosts.added} host dan ${keysAdded} host key ditambahkan`];
  if (hosts.existing > 0) {
    parts.push(`${hosts.existing} host sudah ada dan tidak diubah`);
  }
  if (hosts.skipped.length > 0) {
    const names = hosts.skipped.map(({ name, reason }) => `${name} (${reason})`);
    parts.push(`dilewati: ${names.join(", ")}`);
  }
  if (keysSkipped > 0) {
    parts.push(`${keysSkipped} host key dilewati karena host-nya sudah dikenal dengan key lain`);
  }
  return `Impor selesai. ${parts.join("; ")}.`;
}

const VAULT_NOTICE: Record<VaultImport, string> = {
  missing: "Versi Java tidak punya vault, jadi tidak ada password yang diimpor.",
  imported: "Vault password ikut diimpor; master password-nya sama dengan versi Java.",
  unchanged: "Vault password sudah sama dengan versi Java.",
  kept: "Vault password tidak diganti.",
};

export function App() {
  const [maximized, setMaximized] = useState(false);
  const [maxLook, setMaxLook] = useState<MaxButtonLook>("normal");
  const [backdrop, setBackdrop] = useState<Backdrop>("none");
  const [opacity, setOpacity] = useState(70);
  const [appearanceOpen, setAppearanceOpen] = useState(false);
  const [groups, setGroups] = useState<HostGroup[]>([]);
  /** `undefined` = form tertutup, `null` = host baru. */
  const [editing, setEditing] = useState<Host | null | undefined>(undefined);
  const [tabs, setTabs] = useState<Tab[]>([]);
  const [active, setActive] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const nextTab = useRef(1);

  const report = useCallback((reason: unknown) => setError(String(reason)), []);
  const { ready, theme, themes, problems, terminal, select, duplicate } = useThemes(report);

  useEffect(() => {
    listHosts().then(setGroups, report);
  }, [report]);

  useEffect(() => {
    if (!ready) {
      return;
    }
    windowReady((event) => {
      if (event.kind === "maximized") {
        setMaximized(event.value);
      } else {
        setMaxLook(event.value);
      }
    }).catch(report);
  }, [ready, report]);

  const connect = (host: Host) => {
    const id = nextTab.current++;
    const session = sshSession(id, host.id);
    setError(null);
    setTabs((existing) => [
      ...existing,
      { id, label: host.name, environment: host.environment, session },
    ]);
    setActive(id);
  };
  const closeTab = (id: number) => {
    setTabs((existing) => existing.filter((tab) => tab.id !== id));
    if (id === active) {
      const rest = tabs.filter((tab) => tab.id !== id);
      setActive(rest[rest.length - 1]?.id ?? 0);
    }
  };
  const importFromJava = () => {
    setError(null);
    setNotice(null);
    importHosts()
      .then(async (result) => {
        setGroups(result.groups);
        const hosts = describeImport(result);
        setNotice(hosts);
        setNotice(`${hosts} ${VAULT_NOTICE[await importVault()]}`);
      })
      .catch(report);
  };

  return (
    <div className="app">
      <TitleBar maximized={maximized} maxLook={maxLook}>
        <nav className="tabs">
          {tabs.map(({ id, label, environment }) => (
            <span key={id} className={id === active ? "tab active" : "tab"}>
              <button type="button" onClick={() => setActive(id)}>
                <span className="environment" data-environment={environment} />
                {label}
              </button>
              <button type="button" aria-label={`Tutup ${label}`} onClick={() => closeTab(id)}>
                ×
              </button>
            </span>
          ))}
        </nav>
      </TitleBar>

      {appearanceOpen && (
        <Appearance
          theme={theme}
          themes={themes}
          onTheme={(id) => {
            setNotice(null);
            select(id);
          }}
          onCopyTheme={() => {
            duplicate().then((path) => setNotice(path && `Edit tema ini di ${path}`), report);
          }}
          backdrop={backdrop}
          onBackdrop={setBackdrop}
          opacity={opacity}
          onOpacity={setOpacity}
          onError={report}
        />
      )}

      <div className="workspace">
        <HostPanel
          groups={groups}
          onConnect={connect}
          onEdit={setEditing}
          onImport={importFromJava}
          onSettings={() => setAppearanceOpen(!appearanceOpen)}
        />
        <main style={{ "--terminal-opacity": `${opacity}%` } as CSSProperties}>
          {tabs.length === 0 && <p className="empty">Pilih host di kiri untuk menyambung.</p>}
          {tabs.map(({ id, session }) => (
            <TerminalView
              key={id}
              session={session}
              active={id === active}
              theme={terminal}
              onError={report}
            />
          ))}
        </main>
      </div>

      {(error || notice || problems.length > 0) && (
        <footer>
          {error && <span role="alert">{error}</span>}
          {problems.map(({ file, message }) => (
            <span key={file} role="alert">
              {file}: {message}
            </span>
          ))}
          {notice && <span className="notice">{notice}</span>}
          {(error || notice) && (
            <button
              type="button"
              className="button dismiss"
              onClick={() => {
                setError(null);
                setNotice(null);
              }}
            >
              Tutup pesan
            </button>
          )}
        </footer>
      )}

      {editing !== undefined && (
        <HostForm
          host={editing}
          groups={groups}
          onSave={(host) => saveHost(host).then(setGroups)}
          onDelete={(host) => deleteHost(host.id).then(setGroups)}
          onClose={() => setEditing(undefined)}
        />
      )}
    </div>
  );
}
