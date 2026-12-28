import { type CSSProperties, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { EditsDialog } from "./EditsDialog";
import { emitFileDrag } from "./fileDrag";
import { baseName, printable } from "./files";
import { type CopyTarget, FilePanel, type FolderChange } from "./FilePanel";
import { type FormTarget, HostManager } from "./HostManager";
import { DotGrid } from "./DotGrid";
import { HostPanel, type PanelTarget } from "./HostPanel";
import { HostPanelMenu } from "./HostPanelMenu";
import type { ImportSource } from "./ImportButton";
import { type ActiveWork, activeWork, editsClosedBy, type OpenTab, tabsNeedConfirm } from "./closing";
import { ConfirmDialog } from "./ConfirmDialog";
import { address, hostsIn, isFtp, withDisabled } from "./hosts";
import { HostIcon } from "./HostIcon";
import { Icon, IconPackContext } from "./icons";
import { MessagesContext, messagesFor } from "./i18n";
import {
  changeHosts,
  deleteHosts,
  deleteUser,
  type EditRow,
  type Host,
  type HostChange,
  type HostList,
  importHostFile,
  importHosts,
  importVault,
  listEdits,
  listHosts,
  localSession,
  lockVault,
  type MaxButtonLook,
  rememberVault,
  type SessionNotice,
  saveHost,
  saveUser,
  type ShellChoice,
  shellList,
  sshSession,
  type TerminalSession,
  type ThemeProblem,
  unlockVault,
  type VaultStatus,
  vaultState,
  windowAction,
  windowReady,
  type UserProfile,
} from "./ipc";
import { keepFocus } from "./keepFocus";
import { LogPanel } from "./LogPanel";
import { Menu } from "./Menu";
import { addNotice, type Notice } from "./notices";
import { ReleaseDialog } from "./ReleaseDialog";
import { TerminalView } from "./TerminalView";
import { TitleBar } from "./TitleBar";
import { SettingsDialog } from "./SettingsDialog";
import { useTerminalImage } from "./terminalImage";
import { ShortcutsContext, withKey } from "./ShortcutsContext";
import { actionFor, CLOSE_WINDOW, comboOf, isGlobal, resolveShortcuts, tabNumberOf, zoomed } from "./shortcuts";
import { startTabDrag } from "./tabDrag";
import { cycledTab, movedTab, numberedTab, toggledTab } from "./tabs";
import { QuickConnectDialog } from "./QuickConnectDialog";
import { UserDialog } from "./UserDialog";
import { SnippetManager } from "./SnippetManager";
import { StatusBar } from "./StatusBar";
import { SessionToast, Toast } from "./Toast";
import { ToastHost } from "./ToastHost";
import { TooltipLayer } from "./TooltipLayer";
import { useSettings } from "./useSettings";
import { useThemes } from "./useThemes";
import { useUpdates } from "./useUpdates";

/** Tab SSH ke sebuah host, atau terminal lokal. */
type Tab = {
  id: number;
  session: TerminalSession;
  /** Berapa kali user meminta sambung ulang (atau menjalankan ulang) tab ini. */
  reconnects: number;
} & (
  | {
      kind: "ssh";
      /** Saat tab dibuka. Dipakai kalau host-nya sudah dihapus. */
      host: Host;
      /** Hanya panel file, tanpa terminal. */
      filesOnly: boolean;
    }
  | { kind: "local"; shell: ShellChoice }
);

const tabName = (tab: Tab) => (tab.kind === "ssh" ? tab.host.name : tab.shell.name);

/** Shortcut yang bekerja pada tab: aksinya, atau nomor tab untuk Ctrl+1..9. */
type TabKey = "closeTab" | "nextTab" | "previousTab" | "duplicateTab" | "reconnect" | "toggleFiles" | number;

const NO_HOSTS: HostList = { groups: [], favorites: [], recent: [], users: [] };

export function App() {
  const [maximized, setMaximized] = useState(false);
  const [maxLook, setMaxLook] = useState<MaxButtonLook>("normal");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [releaseDialog, setReleaseDialog] = useState<"update" | "whatsNew" | null>(null);
  const [logOpen, setLogOpen] = useState(false);
  /** Panel log dibersihkan sampai catatan ini; file log tidak disentuh. */
  const [logClearedAfter, setLogClearedAfter] = useState<number | null>(null);
  const [edits, setEdits] = useState<EditRow[]>([]);
  const [editsOpen, setEditsOpen] = useState(false);
  const [snippetsOpen, setSnippetsOpen] = useState(false);
  const [quickOpen, setQuickOpen] = useState(false);
  /** Kelola user yang dibuka dari Quick connect. */
  const [usersOpen, setUsersOpen] = useState(false);
  /** Tab yang panel file-nya dibuka user. Per tab, supaya tab baru selalu mulai dari terminal saja. */
  const [filesTabs, setFilesTabs] = useState<number[]>([]);
  const [connected, setConnected] = useState<ReadonlySet<TerminalSession>>(new Set());
  const [vault, setVault] = useState<VaultStatus | null>(null);
  const [list, setList] = useState(NO_HOSTS);
  /** `null` = pengelola host tertutup. */
  const [manager, setManager] = useState<{ start: FormTarget | null } | null>(null);
  const [tabs, setTabs] = useState<readonly Tab[]>([]);
  /** Shell yang terpasang, dideteksi sekali saat aplikasi dibuka. */
  const [shells, setShells] = useState<ShellChoice[]>([]);
  const [active, setActive] = useState(0);
  // Diisi setiap render, supaya handler tombol di bawah selalu melihat tab terbaru.
  const tabKey = useRef<(key: TabKey, repeat: boolean) => void>(null);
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
  /** Transfer yang masih berjalan per tab. */
  const [transfers, setTransfers] = useState<ReadonlyMap<number, number>>(new Map());
  const reportTransfers = useCallback((tab: number, count: number) => {
    setTransfers((existing) => (existing.get(tab) === count ? existing : new Map(existing).set(tab, count)));
  }, []);
  /** Folder yang sedang dibuka di panel file tiap tab yang tersambung, untuk tujuan "Unggah ke". */
  const [folders, setFolders] = useState<ReadonlyMap<number, string>>(new Map());
  const reportFolder = useCallback((tab: number, path: string | null) => {
    setFolders((existing) => {
      if ((existing.get(tab) ?? null) === path) {
        return existing;
      }
      const next = new Map(existing);
      return path === null ? (next.delete(tab), next) : next.set(tab, path);
    });
  }, []);
  /** Isi folder yang terakhir diubah dari panel lain, supaya panel tab itu memuat ulang. */
  const [folderChange, setFolderChange] = useState<FolderChange | null>(null);
  const reportChange = useCallback((tab: number, directory: string) => {
    setFolderChange((old) => ({ tab, directory, serial: (old?.serial ?? 0) + 1 }));
  }, []);
  /** Yang sedang ditanyakan sebelum ditutup. */
  /** `title` = judul konfirmasinya, sama dengan pilihan yang diklik. */
  const [closing, setClosing] = useState<
    { kind: "tabs"; ids: readonly number[]; title: string } | { kind: "app" } | null
  >(null);
  /** Menu klik kanan tab: tab-nya dan posisi klik. */
  const [tabMenu, setTabMenu] = useState<{ id: number; x: number; y: number } | null>(null);
  const [panelMenu, setPanelMenu] = useState<{ target: PanelTarget; at: { x: number; y: number } } | null>(null);
  const closePanelMenu = useCallback(() => setPanelMenu(null), []);
  const markConnected = useCallback((session: TerminalSession, online: boolean) => {
    setConnected((existing) => {
      const next = new Set(existing);
      next.delete(session);
      return online ? next.add(session) : next;
    });
  }, []);
  const filesOnly = tabs.some((tab) => tab.id === active && tab.kind === "ssh" && tab.filesOnly);
  /** Fokus mengikuti panel yang baru dibuka atau ditutup. Pindah tab tetap memfokuskan terminal. */
  const focusFiles = (files: boolean) => {
    const target = files ? ".file-panel:not([hidden]) .file-list" : ".terminal-pane:not([hidden]) textarea";
    requestAnimationFrame(() => document.querySelector<HTMLElement>(target)?.focus());
  };
  const toggleFiles = (id: number) => {
    setFilesTabs((ids) => toggledTab(ids, id));
    focusFiles(!filesTabs.includes(id));
  };
  useEffect(() => {
    if (filesOnly) {
      document.querySelector<HTMLElement>(".file-panel:not([hidden]) .file-list")?.focus();
    }
  }, [filesOnly]);
  const { ready: settingsReady, settings, saved, change: changeSettings } = useSettings(report);
  const terminalImage = useTerminalImage(saved, report);
  const t = messagesFor(settings.language);
  const updates = useUpdates(settingsReady && settings.autoUpdateCheck, report);
  const [newest] = updates.releases ?? [];
  const { ready: themeReady, theme, themes, problems, terminal, select, duplicate } = useThemes(report);

  const reloadHosts = useCallback(() => {
    listHosts().then(setList, report);
  }, [report]);

  useEffect(() => {
    reloadHosts();
    vaultState(setVault).then(setVault, report);
    shellList().then(setShells, report);
  }, [report, reloadHosts]);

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
      reloadHosts();
    },
    [reloadHosts],
  );
  const bindings = useMemo(
    () => resolveShortcuts(settings.shortcuts, settings.disabledShortcuts),
    [settings.shortcuts, settings.disabledShortcuts],
  );
  const { fontSize } = settings;
  const hasTabs = tabs.length > 0;
  // Shortcut terminal ditangani TerminalView; yang di sini berlaku di mana saja selama tidak ada dialog terbuka.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const combo = comboOf(event);
      // Window tanpa bingkai bawaan tidak selalu menerima Alt+F4 dari webview. Jalannya sama dengan tombol tutup,
      // jadi konfirmasi tetap muncul, juga saat ada dialog terbuka.
      if (combo === CLOSE_WINDOW) {
        event.preventDefault();
        if (!event.repeat) {
          windowAction("close").catch(report);
        }
        return;
      }
      if (document.querySelector("dialog[open]")) {
        return;
      }
      const number = tabNumberOf(combo);
      if (number !== null) {
        event.preventDefault();
        tabKey.current?.(number, event.repeat);
        return;
      }
      const action = actionFor(bindings, combo);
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
      } else if (action === "toggleSidebar") {
        if (!event.repeat) {
          changeSettings({ sidebarHidden: !settings.sidebarHidden });
        }
      } else if (action === "openEdits") {
        setEditsOpen(true);
      } else if (action === "openSnippets") {
        setSnippetsOpen(true);
      } else if (
        action === "closeTab" ||
        action === "nextTab" ||
        action === "previousTab" ||
        action === "duplicateTab" ||
        action === "reconnect" ||
        action === "toggleFiles"
      ) {
        tabKey.current?.(action, event.repeat);
      } else {
        changeSettings({ fontSize: zoomed(fontSize, action) });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [bindings, fontSize, changeSettings, openManager, hasTabs, report, settings.sidebarHidden]);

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
      } else if (event.kind === "closeRequested") {
        setClosing({ kind: "app" });
      } else {
        emitFileDrag(event.value);
      }
    }).catch(report);
  }, [ready, report]);

  const connect = (host: Host, onlyFiles = false) => {
    // Host FTP hanya punya panel file.
    const filesOnly = onlyFiles || isFtp(host);
    const id = nextTab.current++;
    const session = sshSession(id, host.id, filesOnly);
    setTabs((existing) => [...existing, { id, kind: "ssh", host, filesOnly, session, reconnects: 0 }]);
    setActive(id);
  };
  const openShell = (shell: ShellChoice) => {
    const id = nextTab.current++;
    const session = localSession(id, shell.key);
    setTabs((existing) => [...existing, { id, kind: "local", shell, session, reconnects: 0 }]);
    setActive(id);
  };
  const duplicateTab = (tab: Tab) => (tab.kind === "ssh" ? connect(tab.host, tab.filesOnly) : openShell(tab.shell));
  const closeTabs = (ids: readonly number[]) => {
    const closing = new Set(ids);
    for (const tab of tabs) {
      if (closing.has(tab.id)) {
        setSessionNotice(tab.session, null);
        markConnected(tab.session, false);
      }
    }
    setTabs((existing) => existing.filter((tab) => !closing.has(tab.id)));
    setFilesTabs((existing) => existing.filter((id) => !closing.has(id)));
    setTransfers((existing) => {
      const next = new Map(existing);
      for (const id of ids) {
        next.delete(id);
      }
      return next;
    });
    if (closing.has(active)) {
      const rest = tabs.filter((tab) => !closing.has(tab.id));
      setActive(rest[rest.length - 1]?.id ?? 0);
    }
  };
  // Perubahan host langsung berlaku untuk tab yang sudah terbuka.
  const hosts = new Map(hostsIn(list, { kind: "all" }).map((host) => [host.id, host]));
  const current = tabs.map((tab): Tab =>
    tab.kind === "ssh" ? { ...tab, host: hosts.get(tab.host.id) ?? tab.host } : tab,
  );
  // Urut waktu dibuka, bukan urut tab: memindah elemen terminal membuatnya kehilangan fokus dan posisi gulir.
  const panels = [...current].sort((a, b) => a.id - b.id);
  /** Panel file tab lain yang tersambung dan sudah membuka folder, urut posisi tab. */
  const copyTargets = (from: number): CopyTarget[] =>
    current.flatMap((tab) => {
      const path = folders.get(tab.id);
      return tab.kind === "ssh" && tab.id !== from && path !== undefined && connected.has(tab.session)
        ? [{ tab: tab.id, hostName: tab.host.name, path }]
        : [];
    });
  // Terminal lokal tidak ditanyakan saat ditutup: tidak ada koneksi, transfer, atau edit yang ikut hilang.
  const openTabs: OpenTab[] = current.map((tab) => ({
    id: tab.id,
    hostId: tab.kind === "ssh" ? tab.host.id : "",
    name: tabName(tab),
    address: tab.kind === "ssh" ? address(tab.host) : tab.shell.program,
    connected: tab.kind === "ssh" && connected.has(tab.session),
    transfers: transfers.get(tab.id) ?? 0,
  }));
  // Seperti versi Java: tab hanya ditanyakan kalau masih ada yang aktif, dan beberapa tab cukup sekali.
  const askCloseTabs = (ids: readonly number[], title: string = t.app.closeTabTitle) => {
    const closingTabs = openTabs.filter((open) => ids.includes(open.id));
    if (closingTabs.length === 0) {
      return;
    }
    if (tabsNeedConfirm(closingTabs, editsClosedBy(openTabs, closingTabs, edits))) {
      setClosing({ kind: "tabs", ids, title });
    } else {
      closeTabs(ids);
    }
  };
  const askCloseTab = (id: number) => askCloseTabs([id]);
  const othersOf = (id: number) => tabs.filter((tab) => tab.id !== id).map((tab) => tab.id);
  const rightOf = (id: number) =>
    tabs.slice(tabs.findIndex((tab) => tab.id === id) + 1).map((tab) => tab.id);
  // Tab-nya bisa tertutup selagi menunya terbuka, misalnya saat sesinya ditutup server lalu tab ditutup.
  const menuTab = tabMenu && current.find((tab) => tab.id === tabMenu.id);
  const reconnectTab = (id: number) =>
    setTabs((existing) =>
      existing.map((open) => (open.id === id ? { ...open, reconnects: open.reconnects + 1 } : open)),
    );
  tabKey.current = (key, repeat) => {
    const ids = tabs.map((tab) => tab.id);
    if (typeof key === "number" || key === "nextTab" || key === "previousTab") {
      const target =
        typeof key === "number" ? numberedTab(ids, key) : cycledTab(ids, active, key === "nextTab" ? 1 : -1);
      if (target !== null) {
        setActive(target);
      }
      return;
    }
    // Menahan tombol tidak boleh menutup atau membuka banyak tab sekaligus.
    const tab = current.find((open) => open.id === active);
    if (repeat || !tab) {
      return;
    }
    if (key === "closeTab") {
      askCloseTab(tab.id);
    } else if (key === "toggleFiles") {
      // Tab SFTP saja selalu menampilkan panel file, dan terminal lokal tidak punya panel file.
      if (tab.kind === "ssh" && !tab.filesOnly) {
        toggleFiles(tab.id);
      }
    } else if (key === "duplicateTab") {
      duplicateTab(tab);
    } else {
      reconnectTab(tab.id);
    }
  };
  const workLines = (work: readonly ActiveWork[]) =>
    work
      .map((item) =>
        item.kind === "session"
          ? t.app.activeSession(item.name, item.address)
          : item.kind === "transfers"
            ? t.app.activeTransfers(item.name, item.count)
            : t.app.activeEdit(item.path, item.address, item.unsynced),
      )
      .map((line) => `• ${line}`)
      .join("\n");
  const closeQuestion = () => {
    if (closing?.kind === "app") {
      const work = activeWork(openTabs, edits);
      return {
        title: t.app.quitTitle,
        body: work.length > 0 ? t.app.quitActive : t.app.quitBody,
        detail: work.length > 0 ? workLines(work) : undefined,
        accept: t.app.quit,
      };
    }
    if (closing?.kind !== "tabs") {
      return null;
    }
    const closingTabs = openTabs.filter((open) => closing.ids.includes(open.id));
    const [tab] = closingTabs;
    if (!tab) {
      return null;
    }
    const closedEdits = editsClosedBy(openTabs, closingTabs, edits);
    if (closingTabs.length > 1) {
      return {
        title: closing.title,
        body: t.app.closeTabsBody(closingTabs.length),
        detail: workLines(activeWork(closingTabs, closedEdits)),
        accept: closing.title,
      };
    }
    const notes = [
      tab.transfers > 0 ? t.app.closeTabTransfers(tab.transfers) : "",
      closedEdits.length > 0 ? t.app.closeTabEdits(closedEdits.length) : "",
    ];
    return {
      title: closing.title,
      body: [t.app.closeTabBody(tab.name, tab.address), ...notes].filter(Boolean).join(" "),
      accept: closing.title,
    };
  };
  const question = closing && closeQuestion();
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
  /** Id host yang dihapus ikut dibuang dari daftar host nonaktif. */
  const removeHosts = async (ids: string[]) => {
    setList(await deleteHosts(ids));
    changeSettings({ disabledHosts: withDisabled(settings.disabledHosts, ids, false) });
  };
  const storeUser = async (user: UserProfile) => {
    const result = await saveUser(user);
    setList(result.list);
    return result;
  };
  const removeUser = async (id: string) => setList(await deleteUser(id));
  const setDisabled = (keys: string[], off: boolean) =>
    changeSettings({ disabledHosts: withDisabled(settings.disabledHosts, keys, off) });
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
            sidebar={
              <button
                type="button"
                className="sidebar-toggle"
                aria-label={settings.sidebarHidden ? t.panel.show : t.panel.hide}
                aria-pressed={!settings.sidebarHidden}
                data-tip={withKey(settings.sidebarHidden ? t.panel.show : t.panel.hide, bindings.toggleSidebar)}
                onClick={() => changeSettings({ sidebarHidden: !settings.sidebarHidden })}
              >
                <Icon name="sidebar" size={16} />
              </button>
            }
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
            {!settings.sidebarHidden && (
              <HostPanel
                groups={list.groups}
                onConnect={connect}
                shells={shells}
                onOpenShell={openShell}
                onEdit={(host) => openManager({ host, group: "" })}
                onQuickConnect={() => setQuickOpen(true)}
                onManage={() => openManager(null)}
                onImport={(source) => {
                  importFrom(source).then((text) => text && notify(text), report);
                }}
                onError={report}
                collapsed={settings.collapsedGroups}
                onCollapsed={(collapsedGroups) => changeSettings({ collapsedGroups })}
                disabled={settings.disabledHosts}
                onMenu={(target, at) => setPanelMenu({ target, at })}
                onSettings={() => setSettingsOpen(true)}
                logOpen={logOpen}
                onLog={() => setLogOpen(!logOpen)}
                onSnippets={() => setSnippetsOpen(true)}
              />
            )}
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
                  {current.map((tab) => (
                    <span
                      key={tab.id}
                      className={tab.id === active ? "tab active" : "tab"}
                      onContextMenu={(event) => {
                        event.preventDefault();
                        // Seperti versi Java: tab-nya dipilih dulu, jadi jelas tab mana yang dimaksud menu. Menunya dibuka
                        // sesudah terminal tab itu mengambil fokus, supaya Esc dan tombol panah sampai ke menu.
                        setActive(tab.id);
                        const at = { id: tab.id, x: event.clientX, y: event.clientY };
                        requestAnimationFrame(() => setTabMenu(at));
                      }}
                    >
                      <button
                        type="button"
                        onMouseDown={keepFocus}
                        onPointerDown={(event) =>
                          startTabDrag(event, {
                            start: () => setActive(tab.id),
                            drop: (insertion) => setTabs((existing) => movedTab(existing, tab.id, insertion)),
                          })
                        }
                        onClick={() => setActive(tab.id)}
                      >
                        {tab.kind === "ssh" ? (
                          <>
                            <HostIcon host={tab.host} icon={tab.filesOnly ? "sftp" : undefined} />
                          </>
                        ) : (
                          <Icon name="terminal" className="shell-icon" />
                        )}
                        {tabName(tab)}
                      </button>
                      <button
                        type="button"
                        aria-label={t.app.closeTab(tabName(tab))}
                        onClick={() => askCloseTab(tab.id)}
                      >
                        <Icon name="close" />
                      </button>
                    </span>
                  ))}
                </nav>
              )}
              {tabMenu && menuTab && (
                <Menu
                  label={t.app.tabMenu(tabName(menuTab))}
                  at={tabMenu}
                  groups={[
                    [
                      {
                        icon: "copy",
                        label: t.shortcuts.actions.duplicateTab,
                        keys: bindings.duplicateTab,
                        run: () => duplicateTab(menuTab),
                      },
                      {
                        icon: "reconnect",
                        label: t.shortcuts.actions.reconnect,
                        keys: bindings.reconnect,
                        run: () => reconnectTab(menuTab.id),
                      },
                    ],
                    [
                      {
                        icon: "close",
                        label: t.shortcuts.actions.closeTab,
                        keys: bindings.closeTab,
                        run: () => askCloseTab(menuTab.id),
                      },
                      ...(othersOf(menuTab.id).length > 0
                        ? [
                            {
                              icon: "close" as const,
                              label: t.app.closeOtherTabs,
                              run: () => askCloseTabs(othersOf(menuTab.id), t.app.closeOtherTabs),
                            },
                          ]
                        : []),
                      ...(rightOf(menuTab.id).length > 0
                        ? [
                            {
                              icon: "close" as const,
                              label: t.app.closeTabsRight,
                              run: () => askCloseTabs(rightOf(menuTab.id), t.app.closeTabsRight),
                            },
                          ]
                        : []),
                    ],
                  ]}
                  onClose={() => {
                    setTabMenu(null);
                    document.querySelector<HTMLElement>(".terminal-pane:not([hidden]) textarea")?.focus();
                  }}
                />
              )}
              <div className="panes">
                <main
                  data-terminal={hasTabs || undefined}
                  data-files-only={filesOnly || undefined}
                  data-image={terminalImage ? "" : undefined}
                >
                  {terminalImage && hasTabs && (
                    <div className="terminal-image" aria-hidden="true">
                      <div style={{ backgroundImage: `url("${terminalImage}")` }} />
                    </div>
                  )}
                  {tabs.length === 0 && (
                    <>
                      <DotGrid />
                      <p className="empty">
                        {settings.sidebarHidden ? t.app.pickHostFolded(bindings.toggleSidebar) : t.app.pickHost}
                      </p>
                    </>
                  )}
                  {panels.map((tab) => (
                    <TerminalView
                      key={tab.id}
                      session={tab.session}
                      reconnects={tab.reconnects}
                      active={tab.id === active && !(tab.kind === "ssh" && tab.filesOnly)}
                      theme={terminal}
                      settings={settings}
                      shortcuts={bindings}
                      hostName={tabName(tab)}
                      guarded={tab.kind === "ssh" && tab.host.guarded}
                      onError={report}
                      onNotify={notify}
                      onSettings={changeSettings}
                      onOpenSnippets={() => setSnippetsOpen(true)}
                      onEnded={setSessionNotice}
                      onConnected={markConnected}
                      onHostChanged={reloadHosts}
                    />
                  ))}
                  <ToastHost>
                    {current.map((tab) => {
                      const notice = ended.get(tab.session);
                      return (
                        notice && (
                          <SessionToast
                            key={tab.id}
                            hostName={tabName(tab)}
                            notice={notice}
                            onShowTab={tab.id === active ? undefined : () => setActive(tab.id)}
                            onShowLog={() => setLogOpen(true)}
                            onDismiss={() => setSessionNotice(tab.session, null)}
                          />
                        )
                      );
                    })}
                    {appToasts}
                  </ToastHost>
                </main>
                {panels.map((tab) =>
                  tab.kind === "ssh" && (
                  <FilePanel
                    key={tab.id}
                    tab={tab.id}
                    hostId={tab.host.id}
                    uploads={edits.filter(({ host, status }) => host === tab.host.id && status === "uploading")}
                    openWith={settings.openWith}
                    columns={settings.fileColumns}
                    onColumns={(fileColumns) => changeSettings({ fileColumns })}
                    localPanel={settings.fileLocalPanel}
                    onLocalPanel={(fileLocalPanel) => changeSettings({ fileLocalPanel })}
                    hostName={tab.host.name}
                    sudo={!isFtp(tab.host)}
                    copyTargets={copyTargets(tab.id)}
                    onFolder={reportFolder}
                    changed={folderChange}
                    onChanged={reportChange}
                    connected={connected.has(tab.session)}
                    visible={(filesTabs.includes(tab.id) || tab.filesOnly) && tab.id === active}
                    fill={tab.filesOnly}
                    width={settings.filePanelWidth}
                    onWidth={(filePanelWidth) => changeSettings({ filePanelWidth })}
                    onClose={() => toggleFiles(tab.id)}
                    onNotify={notify}
                    onTransfers={reportTransfers}
                  />
                  ),
                )}
              </div>
              {logOpen && (
                <LogPanel
                  clearedAfter={logClearedAfter}
                  onClear={setLogClearedAfter}
                  onClose={() => setLogOpen(false)}
                  onError={report}
                />
              )}
            </div>
          </div>
          <StatusBar onError={report} />

          {panelMenu && (
            <HostPanelMenu
              target={panelMenu.target}
              at={panelMenu.at}
              list={list}
              disabled={settings.disabledHosts}
              onConnect={connect}
              onOpenFiles={(host) => connect(host, true)}
              onOpenShell={openShell}
              onForm={openManager}
              onChange={change}
              onDelete={removeHosts}
              onDisabled={setDisabled}
              onNotify={notify}
              onError={report}
              onClose={closePanelMenu}
            />
          )}

          {manager && (
            <HostManager
              list={list}
              start={manager.start}
              onChange={change}
              onDelete={removeHosts}
              onSaveUser={storeUser}
              onDeleteUser={removeUser}
              onConnect={(hosts) => {
                setManager(null);
                hosts.forEach((host) => connect(host));
              }}
              onSave={async (host, draft) => {
                const result = await saveHost(host, draft);
                if (result) {
                  setList(result.list);
                }
                return result;
              }}
              onImport={importFrom}
              onNotify={notify}
              shells={shells}
              onOpenShell={(shell) => {
                setManager(null);
                openShell(shell);
              }}
              disabled={settings.disabledHosts}
              onDisabled={setDisabled}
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
              onLock={() => void lockVault().catch(report)}
              onUnlock={() => void unlockVault().catch(report)}
              updates={updates}
              onShowUpdate={() => setReleaseDialog("update")}
              onWhatsNew={() => setReleaseDialog("whatsNew")}
              onError={report}
              onClose={() => setSettingsOpen(false)}
            />
          )}

          {question && (
            <ConfirmDialog
              {...question}
              onAnswer={(accepted) => {
                const answered = closing;
                setClosing(null);
                if (!accepted || !answered) {
                  // Seperti versi Java: batal kembali ke terminal.
                  document.querySelector<HTMLElement>(".terminal-pane:not([hidden]) textarea")?.focus();
                  return;
                }
                if (answered.kind === "app") {
                  windowAction("quit").catch(report);
                } else {
                  closeTabs(answered.ids);
                }
              }}
            />
          )}
          {editsOpen && <EditsDialog edits={edits} onError={report} onClose={() => setEditsOpen(false)} />}
          {quickOpen && (
            <QuickConnectDialog
              hosts={hostsIn(list, { kind: "all" })}
              users={list.users}
              onManageUsers={() => setUsersOpen(true)}
              onConnect={(host) => connect(host)}
              onClose={() => setQuickOpen(false)}
            />
          )}
          {usersOpen && (
            <UserDialog
              users={list.users}
              hosts={hostsIn(list, { kind: "all" })}
              onSave={storeUser}
              onDelete={removeUser}
              onClose={() => setUsersOpen(false)}
            />
          )}
          {snippetsOpen && (
            <SnippetManager
              groups={list.groups}
              onNotify={notify}
              onClose={() => setSnippetsOpen(false)}
            />
          )}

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
