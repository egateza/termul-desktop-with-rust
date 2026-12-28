import {
  type KeyboardEvent,
  type MouseEvent,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { ConfirmDialog } from "./ConfirmDialog";
import { closeOnEscape } from "./dialogs";
import { GroupDialog } from "./GroupDialog";
import { HostDetail, ShellDetail } from "./HostDetail";
import { HostForm } from "./HostForm";
import {
  address,
  duplicateChange,
  hostsIn,
  matches,
  NO_SELECTION,
  type Selection,
  select,
  shellKey,
  shifted,
  type View,
} from "./hosts";
import { matchesWords } from "./search";
import { useMessages } from "./i18n";
import { HostIcon } from "./HostIcon";
import { Icon, type IconName } from "./icons";
import { ExportDialog } from "./ExportDialog";
import { ImportButton, type ImportSource } from "./ImportButton";
import { useShortcut } from "./ShortcutsContext";
import { UserDialog } from "./UserDialog";
import {
  exportHosts,
  exportPreview,
  type Host,
  type HostChange,
  type HostInput,
  type HostList,
  javaFound,
  type SaveResult,
  type ShellChoice,
  type UserProfile,
} from "./ipc";

/** `host` null = host baru, dengan `group` sebagai grup awalnya. */
export interface FormTarget {
  host: Host | null;
  group: string;
}

interface Props {
  list: HostList;
  /** Form yang langsung terbuka, kalau datang dari tombol Tambah atau Edit di panel host. */
  start: FormTarget | null;
  onChange: (change: HostChange) => Promise<HostList>;
  onDelete: (ids: string[]) => Promise<void>;
  onSaveUser: (user: UserProfile) => Promise<SaveResult>;
  onDeleteUser: (id: string) => Promise<void>;
  onConnect: (hosts: Host[]) => void;
  /** `null` kalau dibatalkan user; form-nya tetap terbuka. */
  onSave: (host: HostInput, draft: string) => Promise<SaveResult | null>;
  /** Hasilnya ringkasan untuk ditampilkan, atau `null` kalau dibatalkan. */
  onImport: (source: ImportSource) => Promise<string | null>;
  onNotify: (text: string, options?: { failed?: boolean }) => void;
  /** Shell yang terpasang, untuk tampilan Terminal lokal. */
  shells: readonly ShellChoice[];
  onOpenShell: (shell: ShellChoice) => void;
  /** Id host dan `shellKey` yang dinonaktifkan: tidak tampil di panel host. */
  disabled: readonly string[];
  onDisabled: (keys: string[], disabled: boolean) => void;
  /** Digambar di dalam dialog, karena semua yang di luar dialog modal tertutup dan tidak bisa diklik. */
  onClose: () => void;
}

export function HostManager(props: Props) {
  const { list, onChange, onNotify } = props;
  const t = useMessages();
  const shortcut = useShortcut("openManager");
  const dialog = useRef<HTMLDialogElement>(null);
  const searchField = useRef<HTMLInputElement>(null);
  const rows = useRef<HTMLDivElement>(null);
  const [chosenView, setView] = useState<View>({ kind: "all" });
  const [query, setQuery] = useState("");
  const [selection, setSelection] = useState(
    props.start?.host ? select(NO_SELECTION, [], props.start.host.id, "only") : NO_SELECTION,
  );
  /** `key` membuat form berikutnya mulai dari isian baru. */
  const [form, setForm] = useState(props.start && { ...props.start, key: 0 });
  const touched = useRef(false);
  const [saving, setSaving] = useState(false);
  /** Aksi yang menunggu user setuju membuang isian form. */
  const [discarding, setDiscarding] = useState<{ action: () => void } | null>(null);
  const [sorting, setSorting] = useState(false);
  const [managingGroups, setManagingGroups] = useState(false);
  const [managingUsers, setManagingUsers] = useState(false);
  const [deleting, setDeleting] = useState<Host[] | null>(null);
  const [exporting, setExporting] = useState(false);
  /** Kunci shell yang dipilih di tampilan Terminal lokal. */
  const [shellPick, setShellPick] = useState<string | null>(null);

  useEffect(() => {
    dialog.current?.showModal();
    const firstField = dialog.current?.querySelector<HTMLElement>(".host-form [name=name]");
    (firstField ?? rows.current)?.focus();
  }, []);

  // Grup yang sedang dibuka bisa hilang karena dihapus atau host terakhirnya dipindah.
  const groupGone =
    chosenView.kind === "group" &&
    chosenView.name !== "" &&
    !list.groups.some(({ name }) => name === chosenView.name);
  const view: View = groupGone ? { kind: "all" } : chosenView;
  const group = view.kind === "group" ? view.name : "";
  const all = hostsIn(list, { kind: "all" });
  const inView = hostsIn(list, view);
  const shown = sorting ? inView : inView.filter((host) => matches(host, query));
  const order = shown.map(({ id }) => id);
  const local = view.kind === "local";
  const shells = local ? props.shells.filter(({ name, program }) => matchesWords([name, program], query)) : [];
  const shell = shells.find(({ key }) => key === shellPick) ?? shells[0];

  // Tanpa pilihan, baris pertama dianggap terpilih supaya detailnya selalu terisi.
  const picked = shown.filter(({ id }) => selection.ids.includes(id));
  const selected = picked.length > 0 ? picked : shown.slice(0, 1);
  // Selama mengisi host baru, tidak ada baris yang sedang ditampilkan di kanan.
  const highlighted = form && !form.host ? [] : selected;
  const only = selected.length === 1 ? selected[0] : undefined;
  const cursor = shown.find(({ id }) => id === selection.cursor) ?? selected[0];
  const current =
    picked.length > 0 || !cursor ? selection : select(NO_SELECTION, order, cursor.id, "only");

  const cursorId = cursor?.id;
  const activeRow = local ? shell && `shell-${shell.key}` : cursorId && `host-${cursorId}`;
  useEffect(() => {
    if (activeRow) {
      document.getElementById(activeRow)?.scrollIntoView({ block: "nearest" });
    }
  }, [activeRow]);

  const fail = useCallback(
    (reason: unknown) => onNotify(String(reason), { failed: true }),
    [onNotify],
  );
  const run = (action: Promise<unknown>, done?: string) => {
    action.then(() => done && onNotify(done), fail);
  };

  const closeForm = () => {
    if (form) {
      touched.current = false;
      setForm(null);
      // Fokus tadinya di form yang sekarang hilang.
      rows.current?.focus();
    }
  };
  /** Semua yang menutup atau mengganti form lewat sini, supaya isian yang belum disimpan tidak hilang diam-diam. */
  const leave = (action: () => void) => {
    if (saving) {
      return;
    }
    if (form && touched.current) {
      setDiscarding({ action });
    } else {
      closeForm();
      action();
    }
  };
  const openForm = (host: Host | null) =>
    setForm({ host, group, key: (form?.key ?? 0) + 1 });
  const save = async (input: HostInput, draft: string) => {
    setSaving(true);
    try {
      const result = await props.onSave(input, draft);
      if (!result) {
        return;
      }
      const { list: next, secretsProblem } = result;
      const known = new Set(all.map(({ id }) => id));
      const id = form?.host?.id;
      const saved = hostsIn(next, { kind: "all" }).find((host) =>
        id ? host.id === id : !known.has(host.id),
      );
      closeForm();
      if (saved) {
        // Hasilnya selalu terlihat, walaupun pindah grup atau tidak cocok dengan pencarian.
        setSelection(select(NO_SELECTION, [], saved.id, "only"));
        if (!hostsIn(next, view).some((host) => host.id === saved.id)) {
          setView({ kind: "group", name: saved.group });
        }
        if (!matches(saved, query)) {
          setQuery("");
        }
      }
      onNotify(secretsProblem ?? t.manager.saved(input.name), { failed: !!secretsProblem });
    } finally {
      setSaving(false);
    }
  };

  const open = (next: View) => {
    setView(next);
    setSelection(NO_SELECTION);
    // Urutan hanya berlaku di dalam satu grup.
    setSorting(sorting && next.kind === "group");
  };
  const toggleSorting = () => {
    if (!sorting && view.kind !== "group") {
      const first = list.groups.find(({ name, hosts }) => name && hosts.length > 0);
      open({ kind: "group", name: first?.name ?? "" });
    }
    setSorting(!sorting);
  };
  const move = (host: Host, step: -1 | 1) => {
    const ids = shifted(order, host.id, step);
    if (ids) {
      setSelection(select(NO_SELECTION, order, host.id, "only"));
      run(onChange({ kind: "orderHosts", ids }));
    }
  };
  const toggleFavorite = ({ id }: Host) =>
    run(onChange({ kind: "setFavorite", id, favorite: !list.favorites.includes(id) }));
  const duplicate = (host: Host) => {
    const request = duplicateChange(host, all, t.manager.copyName);
    const { copy } = request;
    const copied = onChange(request).then((next) => {
      setQuery("");
      setView({ kind: "group", name: host.group });
      setSelection({ ids: [copy], anchor: copy, cursor: copy });
      const created = hostsIn(next, { kind: "all" }).find(({ id }) => id === copy);
      if (created) {
        setForm({ host: created, group: "", key: (form?.key ?? 0) + 1 });
      }
    });
    run(copied, t.manager.duplicated);
  };

  const pick = (next: Selection) => leave(() => setSelection(next));
  const onRowClick = (event: MouseEvent, host: Host) => {
    const mode = event.shiftKey ? "range" : event.ctrlKey || event.metaKey ? "toggle" : "only";
    pick(select(current, order, host.id, mode));
  };

  const onShellKey = (event: KeyboardEvent) => {
    const index = shell ? shells.indexOf(shell) : -1;
    const targets: Record<string, number> = {
      ArrowUp: index - 1,
      ArrowDown: index + 1,
      Home: 0,
      End: shells.length - 1,
    };
    const target = targets[event.key];
    if (target !== undefined) {
      event.preventDefault();
      const next = shells[target];
      if (next) {
        setShellPick(next.key);
      }
    } else if (event.key === "Enter" && shell) {
      event.preventDefault();
      props.onOpenShell(shell);
    }
  };

  const onListKey = (event: KeyboardEvent) => {
    if (local) {
      onShellKey(event);
      return;
    }
    const index = cursor ? order.indexOf(cursor.id) : -1;
    const targets: Record<string, number> = {
      ArrowUp: index - 1,
      ArrowDown: index + 1,
      Home: 0,
      End: order.length - 1,
    };
    const target = targets[event.key];
    if (target !== undefined) {
      event.preventDefault();
      const id = order[target];
      if (event.altKey) {
        if (sorting && cursor && event.key.startsWith("Arrow")) {
          move(cursor, event.key === "ArrowUp" ? -1 : 1);
        }
      } else if (id) {
        pick(select(current, order, id, event.shiftKey ? "range" : "only"));
      }
    } else if (event.key === "Enter" && !sorting && selected.length > 0) {
      event.preventDefault();
      leave(() => props.onConnect(selected));
    } else if (event.key === "F2" && only) {
      leave(() => openForm(only));
    } else if (event.key === "Delete" && selected.length > 0) {
      leave(() => setDeleting(selected));
    } else if (event.ctrlKey && event.key.toLowerCase() === "a") {
      event.preventDefault();
      pick({ ids: order, anchor: order[0] ?? null, cursor: cursorId ?? null });
    }
  };

  // Satu lapis setiap kali: form, lalu mode urut, lalu dialog ini.
  const escape = closeOnEscape(() => {
    if (form) {
      leave(() => {});
    } else if (sorting) {
      setSorting(false);
    } else {
      dialog.current?.close();
    }
  });
  const onKey = (event: KeyboardEvent) => {
    escape.onKeyDown(event);
    if (!event.ctrlKey || event.shiftKey || event.altKey || event.repeat) {
      return;
    }
    const key = event.key.toLowerCase();
    if (key === "f") {
      searchField.current?.focus();
      searchField.current?.select();
    } else if (key === "n") {
      event.preventDefault();
      leave(() => openForm(null));
    } else if (key === "e" && all.length > 0) {
      event.preventDefault();
      setExporting(true);
    } else if (key === "d" && only) {
      event.preventDefault();
      leave(() => duplicate(only));
    }
  };

  const navItem = (target: View, label: string, count: number, depth = 0) => {
    const active =
      target.kind === "group"
        ? view.kind === "group" && view.name === target.name
        : view.kind === target.kind;
    const icons: Record<View["kind"], IconName> = {
      all: "host",
      favorites: "favorite",
      recent: "history",
      local: "terminal",
      group: "folder",
    };
    return (
      <button
        key={target.kind === "group" ? `group:${target.name}` : target.kind}
        type="button"
        aria-current={active || undefined}
        style={{ paddingLeft: 10 + depth * 14 }}
        onClick={() => leave(() => open(target))}
      >
        <Icon name={icons[target.kind]} />
        <span>{label}</span>
        <span>{count}</span>
      </button>
    );
  };

  const row = (host: Host, index: number) => {
    const starred = list.favorites.includes(host.id);
    return (
      <div
        key={host.id}
        id={`host-${host.id}`}
        className="host-row"
        data-disabled={props.disabled.includes(host.id) || undefined}
        role="option"
        aria-selected={highlighted.includes(host)}
        onClick={(event) => onRowClick(event, host)}
        onDoubleClick={() => !sorting && leave(() => props.onConnect([host]))}
      >
        {/* Untuk mouse; dari keyboard ada tombol yang sama di panel detail. */}
        <span
          className="star"
          data-on={starred || undefined}
          data-tip={starred ? t.manager.removeFavorite : t.manager.addFavorite}
          onClick={(event) => {
            event.stopPropagation();
            toggleFavorite(host);
          }}
          onDoubleClick={(event) => event.stopPropagation()}
        >
          <Icon name="favorite" />
        </span>
        <span className="row-name" data-tip={host.name}>
          <HostIcon host={host} />
          {host.name}
        </span>
        <span className="row-address">{address(host)}</span>
        {sorting ? (
          <span>
            {([-1, 1] as const).map((step) => (
              <button
                key={step}
                type="button"
                className={step < 0 ? "plain up" : "plain down"}
                tabIndex={-1}
                disabled={index + step < 0 || index + step >= shown.length}
                aria-label={step < 0 ? t.manager.moveUp(host.name) : t.manager.moveDown(host.name)}
                onClick={(event) => {
                  event.stopPropagation();
                  move(host, step);
                }}
              >
                <Icon name="chevron-down" className={step < 0 ? "flip" : undefined} />
              </button>
            ))}
          </span>
        ) : (
          <span className="badges">
            <span>{t.manager.badges[host.authMethod]}</span>
            {host.jumpHostId && <span>{t.manager.badgeJump}</span>}
            {props.disabled.includes(host.id) && <span>{t.manager.badgeDisabled}</span>}
          </span>
        )}
      </div>
    );
  };

  const shellRow = (choice: ShellChoice) => {
    const off = props.disabled.includes(shellKey(choice.key));
    return (
      <div
        key={choice.key}
        id={`shell-${choice.key}`}
        className="host-row"
        data-disabled={off || undefined}
        role="option"
        aria-selected={choice === shell}
        onClick={() => leave(() => setShellPick(choice.key))}
        onDoubleClick={() => props.onOpenShell(choice)}
      >
        <Icon name="terminal" />
        <span className="row-name" data-tip={choice.name}>
          {choice.name}
        </span>
        <span className="row-address">{choice.program}</span>
        <span className="badges">{off && <span>{t.manager.badgeDisabled}</span>}</span>
      </div>
    );
  };

  const emptyText = local
    ? t.manager.noShells
    : all.length === 0 ? t.panel.empty : inView.length > 0 ? t.panel.noMatch : t.manager.emptyView;

  return (
    <>
      <dialog
        ref={dialog}
        className="modal manager"
        aria-label={t.manager.title}
        tabIndex={escape.tabIndex}
        onKeyDown={onKey}
        onClose={props.onClose}
      >
        <header>
          <h1>{t.manager.title}</h1>
          <span className="muted">{shortcut}</span>
          <button
            type="button"
            className="plain close"
            aria-label={t.manager.close}
            onClick={() => leave(() => dialog.current?.close())}
          >
            <Icon name="close" />
          </button>
        </header>

        <div className="manager-tools">
          <input
            ref={searchField}
            className="field"
            type="search"
            placeholder={t.manager.search}
            aria-label={t.manager.search}
            spellCheck={false}
            disabled={sorting}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "ArrowDown" || event.key === "Enter") {
                event.preventDefault();
                rows.current?.focus();
              } else if (event.key === "Escape" && query) {
                // Esc pertama hanya mengosongkan pencarian.
                event.preventDefault();
                setQuery("");
              }
            }}
          />
          {/* Hitungannya untuk host; di tampilan Terminal lokal dibiarkan kosong supaya tombolnya tetap di kanan. */}
          <span className="muted">{local ? "" : t.manager.count(shown.length, all.length)}</span>
          <ImportButton
            texts={t.import}
            javaFound={javaFound}
            onError={fail}
            onImport={(source) => {
              props.onImport(source).then((text) => text && onNotify(text), fail);
            }}
          />
          <button
            type="button"
            className="button export"
            data-tip={t.export.tip}
            disabled={all.length === 0}
            onClick={() => setExporting(true)}
          >
            <Icon name="export" />
            {t.export.button}
          </button>
          <button
            type="button"
            className="button sort"
            aria-pressed={sorting}
            disabled={all.length < 2}
            onClick={() => leave(toggleSorting)}
          >
            <Icon name={sorting ? "check" : "sort"} />
            {sorting ? t.manager.sortDone : t.manager.sort}
          </button>
          <button
            type="button"
            className="button primary new"
            data-tip="Ctrl+N"
            onClick={() => leave(() => openForm(null))}
          >
            <Icon name="host-add" />
            {t.manager.newHost}
          </button>
        </div>

        <div className="manager-body" data-form={form ? true : undefined}>
          <nav aria-label={t.manager.views}>
            <div className="nav-items">
              {navItem({ kind: "all" }, t.manager.all, all.length)}
              {navItem({ kind: "favorites" }, t.manager.favorites, list.favorites.length)}
              {navItem({ kind: "recent" }, t.manager.recent, list.recent.length)}
              {navItem({ kind: "local" }, t.panel.localTerminals, props.shells.length)}
              <h2>{t.manager.groups}</h2>
              {list.groups
                .filter(({ name }) => name)
                .map(({ name, hosts }) => {
                  const path = name.split("/");
                  const label = path[path.length - 1] ?? name;
                  return navItem({ kind: "group", name }, label, hosts.length, path.length - 1);
                })}
              {navItem(
                { kind: "group", name: "" },
                t.common.ungrouped,
                hostsIn(list, { kind: "group", name: "" }).length,
              )}
            </div>
            <button
              type="button"
              className="manage-groups"
              onClick={() => leave(() => setManagingGroups(true))}
            >
              <Icon name="settings" />
              <span>{t.manager.manageGroups}</span>
            </button>
            <button type="button" className="manage-groups" onClick={() => leave(() => setManagingUsers(true))}>
              <Icon name="user" />
              <span>{t.manager.manageUsers}</span>
            </button>
          </nav>

          <section className="manager-list">
            {sorting && (
              <p className="sort-hint">{t.manager.sortHint(group || t.common.ungrouped)}</p>
            )}
            <div className="host-row columns" aria-hidden="true">
              <span />
              <span>{t.manager.columnName}</span>
              <span className="row-address">{local ? t.manager.columnProgram : t.manager.columnAddress}</span>
              <span>{sorting || local ? "" : t.manager.columnAuth}</span>
            </div>
            <div
              ref={rows}
              className="rows"
              role="listbox"
              aria-label={t.manager.list}
              aria-multiselectable="true"
              aria-activedescendant={activeRow || undefined}
              tabIndex={0}
              onKeyDown={onListKey}
            >
              {local ? shells.map(shellRow) : shown.map(row)}
              {(local ? shells : shown).length === 0 && <p className="empty">{emptyText}</p>}
            </div>
          </section>

          {form ? (
            <HostForm
              key={form.key}
              host={form.host}
              group={form.group}
              groups={list.groups}
              users={list.users}
              onManageUsers={() => setManagingUsers(true)}
              onSave={save}
              saving={saving}
              onTouch={() => {
                touched.current = true;
              }}
              onCancel={() => leave(() => {})}
            />
          ) : local ? (
            <ShellDetail
              shell={shell}
              disabled={!!shell && props.disabled.includes(shellKey(shell.key))}
              onOpen={props.onOpenShell}
              onDisabled={(choice, off) => props.onDisabled([shellKey(choice.key)], off)}
            />
          ) : (
            <HostDetail
              // Password profil user bisa berubah di Kelola user, jadi dibaca ulang setelahnya.
              key={String(managingUsers)}
              list={list}
              disabled={props.disabled}
              onDisabled={(hosts, off) => props.onDisabled(hosts.map(({ id }) => id), off)}
              hosts={all}
              selected={selected}
              onFavorite={toggleFavorite}
              onConnect={props.onConnect}
              onEdit={openForm}
              onDuplicate={duplicate}
              onDelete={setDeleting}
              onError={fail}
              onNotify={onNotify}
              onMove={(hosts, target) =>
                run(
                  onChange({ kind: "moveHosts", ids: hosts.map(({ id }) => id), group: target }),
                  t.manager.moved(hosts.length, target || t.common.ungrouped),
                )
              }
            />
          )}
        </div>

        <footer>
          <span className="muted">{t.manager.hint}</span>
        </footer>
      </dialog>

      {managingGroups && (
        <GroupDialog
          groups={list.groups}
          onChange={onChange}
          onRenamed={(from, to) => {
            if (group === from || group.startsWith(`${from}/`)) {
              setView({ kind: "group", name: to + group.slice(from.length) });
            }
          }}
          onClose={() => setManagingGroups(false)}
        />
      )}
      {managingUsers && (
        <UserDialog
          users={list.users}
          hosts={all}
          onSave={props.onSaveUser}
          onDelete={props.onDeleteUser}
          onClose={() => setManagingUsers(false)}
        />
      )}
      {discarding && (
        <ConfirmDialog
          title={t.manager.discardTitle}
          body={t.manager.discardBody}
          accept={t.manager.discard}
          onAnswer={(accepted) => {
            setDiscarding(null);
            if (accepted) {
              closeForm();
              discarding.action();
            }
          }}
        />
      )}
      {exporting && (
        <ExportDialog
          texts={t.export}
          preview={exportPreview}
          save={(ids) => exportHosts(ids).then((result) => result?.path ?? null)}
          all={all}
          shown={shown}
          picked={selected}
          onNotify={(text) => onNotify(text)}
          onError={fail}
          onClose={() => setExporting(false)}
        />
      )}
      {deleting && (
        <ConfirmDialog
          title={t.manager.deleteTitle(deleting.map(({ name }) => name))}
          body={t.manager.deleteBody}
          accept={t.common.delete}
          onAnswer={(accepted) => {
            setDeleting(null);
            if (accepted) {
              run(
                props.onDelete(deleting.map(({ id }) => id)),
                t.manager.deleted(deleting.length),
              );
            }
          }}
        />
      )}
    </>
  );
}
