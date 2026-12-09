import { type CSSProperties, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { EditsDialog } from "./EditsDialog";
import { emitFileDrag } from "./fileDrag";
import { baseName, printable } from "./files";
import { FilePanel } from "./FilePanel";
import { type FormTarget, HostManager } from "./HostManager";
import { HostPanel } from "./HostPanel";
import type { ImportSource } from "./ImportButton";
import { hostsIn } from "./hosts";
import { Icon, IconPackContext } from "./icons";
import { MessagesContext, messagesFor } from "./i18n";
import {
  changeHosts,
  deleteHosts,
  type EditRow,
  type Host,
  type HostChange,
  type HostList,
  importHostFile,
  importHosts,
  importVault,
  listEdits,
  listHosts,
  lockVault,
  type MaxButtonLook,
  rememberVault,
  type SessionNotice,
  saveHost,
  sshSession,
  type TerminalSession,
  type ThemeProblem,
  unlockVault,
  type VaultStatus,
  vaultState,
  windowReady,
} from "./ipc";
import { LogPanel } from "./LogPanel";
import { addNotice, type Notice } from "./notices";
import { ReleaseDialog } from "./ReleaseDialog";
import { TerminalView } from "./TerminalView";
import { TitleBar } from "./TitleBar";
import { SettingsDialog } from "./SettingsDialog";
import { useTerminalImage } from "./terminalImage";
import { ShortcutsContext, withKey } from "./ShortcutsContext";
import { actionFor, comboOf, isGlobal, resolveShortcuts, zoomed } from "./shortcuts";
import { SessionToast, Toast } from "./Toast";
import { TooltipLayer } from "./TooltipLayer";
import { useSettings } from "./useSettings";
import { useThemes } from "./useThemes";
import { useUpdates } from "./useUpdates";

interface Tab {
  id: number;
  /** Saat tab dibuka. Dipakai kalau host-nya sudah dihapus. */
  host: Host;
  session: TerminalSession;
}

const NO_HOSTS: HostList = { groups: [], favorites: [], recent: [] };

export function App() {
  const [maximized, setMaximized] = useState(false);
  const [maxLook, setMaxLook] = useState<MaxButtonLook>("normal");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [releaseDialog, setReleaseDialog] = useState<"update" | "whatsNew" | null>(null);
  const [logOpen, setLogOpen] = useState(false);
  const [edits, setEdits] = useState<EditRow[]>([]);
  const [editsOpen, setEditsOpen] = useState(false);
  const [filesOpen, setFilesOpen] = useState(false);
  const [connected, setConnected] = useState<ReadonlySet<TerminalSession>>(new Set());
  const [vault, setVault] = useState<VaultStatus | null>(null);
  const [list, setList] = useState(NO_HOSTS);
  /** `null` = pengelola host tertutup. */
  const [manager, setManager] = useState<{ start: FormTarget | null } | null>(null);
  const [tabs, setTabs] = useState<Tab[]>([]);
  const [active, setActive] = useState(0);
  const [ended, setEnded] = useState<ReadonlyMap<TerminalSession, SessionNotice>>(new Map());
  const [notices, setNotices] = useState<Notice[]>([]);
  /** Setiap perubahan file membuat object baru, jadi masalah yang muncul lagi tampil lagi. */
  const [closedProblems, setClosedProblems] = useState<ThemeProblem[]>([]);
  const nextTab = useRef(1);
  const nextNotice = useRef(1);

  const notify = useCallback((text: string, { failed = false, keep = false } = {}) => {
    const id = nextNotice.current++;
    setNotices((existing) => addNotice(existing, { id, text, failed, keep }));
  }, []);
  const report = useCallback((reason: unknown) => notify(String(reason), { failed: true }), [notify]);
  const setSessionNotice = useCallback((session: TerminalSession, notice: SessionNotice | null) => {
    setEnded((existing) => {
      const next = new Map(existing);
      next.delete(session);
      return notice ? next.set(session, notice) : next;
    });
  }, []);
  const markConnected = useCallback((session: TerminalSession, online: boolean) => {
    setConnected((existing) => {
      const next = new Set(existing);
      next.delete(session);
      return online ? next.add(session) : next;
    });
  }, []);
  // Hanya saat panelnya dibuka atau ditutup. Pindah tab tetap memfokuskan terminal.
  useEffect(() => {
    const target = filesOpen ? ".file-panel:not([hidden]) .file-list" : ".terminal-pane:not([hidden]) textarea";
    document.querySelector<HTMLElement>(target)?.focus();
  }, [filesOpen]);
  const { ready: settingsReady, settings, saved, change: changeSettings } = useSettings(report);
  const terminalImage = useTerminalImage(saved, report);
  const t = messagesFor(settings.language);
  const updates = useUpdates(settingsReady && settings.autoUpdateCheck, report);
  const [newest] = updates.releases ?? [];
  const { ready: themeReady, theme, themes, problems, terminal, select, duplicate } = useThemes(report);

  useEffect(() => {
    listHosts().then(setList, report);
    vaultState(setVault).then(setVault, report);
  }, [report]);

  useEffect(() => {
    document.documentElement.lang = t.locale;
  }, [t]);

  // Teks notifikasinya mengikuti bahasa yang sedang dipakai, tanpa mendaftar ulang ke Rust.
  const messages = useRef(t);
  useEffect(() => {
    messages.current = t;
  });
  useEffect(() => {
    listEdits((event) => {
      const t = messages.current;
      if (event.kind === "changed") {
        setEdits(event.edits);
      } else if (event.kind === "uploaded") {
        const name = printable(baseName(event.path));
        if (event.backup) {
          notify(t.edits.uploadedRoot(name, printable(event.backup)));
        } else {
          notify(event.lineEndings ? t.edits.lineEndings(name) : t.edits.uploaded(name));
        }
      } else {
        const name = printable(baseName(event.path));
        notify(t.edits.failed(name, printable(event.message)), { failed: true, keep: true });
      }
    }).then(setEdits, report);
  }, [notify, report]);

  const openManager = useCallback(
    (start: FormTarget | null) => {
      setManager({ start });
      // Daftar "Terakhir dipakai" diubah Rust setiap kali sebuah host tersambung.
      listHosts().then(setList, report);
    },
    [report],
  );
  const bindings = useMemo(() => resolveShortcuts(settings.shortcuts), [settings.shortcuts]);
  const { fontSize } = settings;
  const hasTabs = tabs.length > 0;
  // Shortcut terminal ditangani TerminalView; yang di sini berlaku di mana saja selama tidak ada dialog terbuka.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (document.querySelector("dialog[open]")) {
        return;
      }
      const action = actionFor(bindings, comboOf(event));
      if (!action || !isGlobal(action)) {
        return;
      }
      event.preventDefault();
      if (action === "openManager") {
        if (!event.repeat) {
          openManager(null);
        }
      } else if (action === "openSettings") {
        setSettingsOpen(true);
      } else if (action === "toggleFiles") {
        if (!event.repeat && hasTabs) {
          setFilesOpen((open) => !open);
        }
      } else if (action === "openEdits") {
        setEditsOpen(true);
      } else {
        changeSettings({ fontSize: zoomed(fontSize, action) });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [bindings, fontSize, changeSettings, openManager, hasTabs]);

  const ready = themeReady && settingsReady;
  useEffect(() => {
    if (!ready) {
      return;
    }
    windowReady((event) => {
      if (event.kind === "maximized") {
        setMaximized(event.value);
      } else if (event.kind === "maxButton") {
        setMaxLook(event.value);
      } else {
        emitFileDrag(event.value);
      }
    }).catch(report);
  }, [ready, report]);

  const connect = (host: Host) => {
    const id = nextTab.current++;
    const session = sshSession(id, host.id);
    setTabs((existing) => [...existing, { id, host, session }]);
    setActive(id);
  };
  const closeTab = (id: number) => {
    const closing = tabs.find((tab) => tab.id === id);
    if (closing) {
      setSessionNotice(closing.session, null);
      markConnected(closing.session, false);
    }
    setTabs((existing) => existing.filter((tab) => tab.id !== id));
    if (id === active) {
      const rest = tabs.filter((tab) => tab.id !== id);
      setActive(rest[rest.length - 1]?.id ?? 0);
    }
  };
  // Perubahan host langsung berlaku untuk tab yang sudah terbuka.
  const hosts = new Map(hostsIn(list, { kind: "all" }).map((host) => [host.id, host]));
  const current = tabs.map((tab) => ({ ...tab, host: hosts.get(tab.host.id) ?? tab.host }));
  const importFrom = async (source: ImportSource) => {
    if (source === "file") {
      const imported = await importHostFile();
      if (imported) {
        setList(imported.list);
      }
      return imported && t.import.fileResult(imported.hosts);
    }
    const result = await importHosts();
    setList(result.list);
    return t.import.javaResult(result, await importVault());
  };
  const change = async (update: HostChange) => {
    const next = await changeHosts(update);
    setList(next);
    return next;
  };
  const appToasts = (
    <>
      {problems
        .filter((problem) => !closedProblems.includes(problem))
        .map((problem) => (
          <Toast
            key={problem.file}
            title={problem.file}
            message={problem.message}
            failed
            expires={false}
            onDismiss={() => setClosedProblems([...closedProblems.filter((old) => problems.includes(old)), problem])}
          />
        ))}
      {updates.updated && (
        <Toast
          message={t.updates.updated(updates.version)}
          failed={false}
          expires={false}
          onDismiss={updates.dismissUpdated}
        >
          <button
            type="button"
            className="button"
            onClick={() => {
              updates.dismissUpdated();
              setReleaseDialog("whatsNew");
            }}
          >
            <Icon name="history" />
            {t.updates.showWhatsNew}
          </button>
        </Toast>
      )}
      {notices.map(({ id, text, failed, keep }) => (
        <Toast
          key={id}
          message={text}
          failed={failed}
          expires={!keep}
          onDismiss={() => setNotices((existing) => existing.filter((notice) => notice.id !== id))}
        />
      ))}
    </>
  );

  return (
    <MessagesContext value={t}>
      <IconPackContext value={settings.icons}>
        <ShortcutsContext value={bindings}>
        <div className="app">
          <TitleBar
            maximized={maximized}
            maxLook={maxLook}
            badge={
              <>
                {newest && settings.autoUpdateCheck && (
                  <button type="button" className="update-badge" onClick={() => setReleaseDialog("update")}>
                    <Icon name="download" size={14} />
                    {t.updates.badge(newest.version)}
                  </button>
                )}
                {edits.length > 0 && (
                  <button
                    type="button"
                    className="edits-badge"
                    data-failed={edits.some((edit) => edit.status === "failed") || undefined}
                    data-tip={withKey(t.edits.title, bindings.openEdits)}
                    onClick={() => setEditsOpen(true)}
                  >
                    <Icon name={edits.some((edit) => edit.status === "failed") ? "warning" : "file-text"} size={14} />
                    {t.edits.button(edits.length)}
                  </button>
                )}
              </>
            }
          />

          <div className="workspace">
            <HostPanel
              groups={list.groups}
              vault={vault}
              onConnect={connect}
              onEdit={(host) => openManager({ host, group: "" })}
              onManage={() => openManager(null)}
              onImport={(source) => {
                importFrom(source).then((text) => text && notify(text), report);
              }}
              onError={report}
              collapsed={settings.collapsedGroups}
              onCollapsed={(collapsedGroups) => changeSettings({ collapsedGroups })}
              onSettings={() => setSettingsOpen(true)}
              logOpen={logOpen}
              onLog={() => setLogOpen(!logOpen)}
              onLock={() => void lockVault().catch(report)}
              onUnlock={() => void unlockVault().catch(report)}
            />
            <div
              className="content"
              style={
                {
                  "--terminal-opacity": `${settings.opacity}%`,
                  "--image-visibility": `${settings.terminalImageVisibility / 100}`,
                  "--image-blur": `${settings.terminalImageBlur}`,
                } as CSSProperties
              }
            >
              {current.length > 0 && (
                <nav className="tabs tab-strip" aria-label={t.app.tabs}>
                  {current.map(({ id, host }) => (
                    <span key={id} className={id === active ? "tab active" : "tab"}>
                      <button type="button" onClick={() => setActive(id)}>
                        <span className="environment" data-environment={host.environment} />
                        {host.name}
                      </button>
                      <button type="button" aria-label={t.app.closeTab(host.name)} onClick={() => closeTab(id)}>
                        <Icon name="close" size={14} />
                      </button>
                    </span>
                  ))}
                </nav>
              )}
              <div className="panes">
                <main
                  data-terminal={hasTabs || undefined}
                  data-image={terminalImage ? "" : undefined}
                >
                  {terminalImage && hasTabs && (
                    <div className="terminal-image" aria-hidden="true">
                      <div style={{ backgroundImage: `url("${terminalImage}")` }} />
                    </div>
                  )}
                  {tabs.length === 0 && <p className="empty">{t.app.pickHost}</p>}
                  {current.map(({ id, host, session }) => (
                    <TerminalView
                      key={id}
                      session={session}
                      active={id === active}
                      theme={terminal}
                      settings={settings}
                      shortcuts={bindings}
                      hostName={host.name}
                      guarded={host.guarded}
                      onError={report}
                      onEnded={setSessionNotice}
                      onConnected={markConnected}
                    />
                  ))}
                  <div className="toasts">
                    {current.map(({ id, host, session }) => {
                      const notice = ended.get(session);
                      return (
                        notice && (
                          <SessionToast
                            key={id}
                            hostName={host.name}
                            notice={notice}
                            onShowTab={id === active ? undefined : () => setActive(id)}
                            onShowLog={() => setLogOpen(true)}
                            onDismiss={() => setSessionNotice(session, null)}
                          />
                        )
                      );
                    })}
                    {!manager && !settingsOpen && appToasts}
                  </div>
                </main>
                {current.map(({ id, host, session }) => (
                  <FilePanel
                    key={id}
                    tab={id}
                    hostId={host.id}
                    openWith={settings.openWith}
                    columns={settings.fileColumns}
                    onColumns={(fileColumns) => changeSettings({ fileColumns })}
                    localPanel={settings.fileLocalPanel}
                    onLocalPanel={(fileLocalPanel) => changeSettings({ fileLocalPanel })}
                    hostName={host.name}
                    connected={connected.has(session)}
                    visible={filesOpen && id === active}
                    width={settings.filePanelWidth}
                    onWidth={(filePanelWidth) => changeSettings({ filePanelWidth })}
                    onClose={() => setFilesOpen(false)}
                    onNotify={notify}
                  />
                ))}
              </div>
              {logOpen && <LogPanel onClose={() => setLogOpen(false)} onError={report} />}
            </div>
          </div>

          {manager && (
            <HostManager
              list={list}
              start={manager.start}
              onChange={change}
              onDelete={(ids) => deleteHosts(ids).then(setList)}
              onConnect={(hosts) => {
                setManager(null);
                hosts.forEach(connect);
              }}
              onSave={async (host, draft) => {
                const result = await saveHost(host, draft);
                setList(result.list);
                return result;
              }}
              onImport={importFrom}
              onNotify={notify}
              toasts={appToasts}
              onClose={() => setManager(null)}
            />
          )}

          {settingsOpen && (
            <SettingsDialog
              theme={theme}
              themes={themes}
              onTheme={select}
              onCopyTheme={() => {
                // Lokasi filenya masih dibutuhkan selama mencari filenya.
                duplicate().then(
                  (path) => path && notify(t.app.themeCopied(path), { keep: true }),
                  report,
                );
              }}
              settings={settings}
              onSettings={changeSettings}
              vault={vault}
              onRemember={(remember) => void rememberVault(remember).catch(report)}
              updates={updates}
              onShowUpdate={() => setReleaseDialog("update")}
              onWhatsNew={() => setReleaseDialog("whatsNew")}
              onError={report}
              toasts={appToasts}
              onClose={() => setSettingsOpen(false)}
            />
          )}

          {editsOpen && <EditsDialog edits={edits} onError={report} onClose={() => setEditsOpen(false)} />}

          {releaseDialog && (
            <ReleaseDialog
              version={updates.version}
              newer={releaseDialog === "update" ? (updates.releases ?? []) : null}
              tabs={tabs.length}
              edits={edits.length}
              onError={report}
              onClose={() => setReleaseDialog(null)}
            />
          )}
        </div>
        <TooltipLayer />
        </ShortcutsContext>
      </IconPackContext>
    </MessagesContext>
  );
}
