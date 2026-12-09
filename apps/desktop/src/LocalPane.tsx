import {
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { FileFieldDialog } from "./FileFieldDialog";
import { forgetFileIcons, iconExtension, iconKey, useFileIcons } from "./fileIcons";
import {
  copyablePaths,
  formatSize,
  isNewName,
  localCrumbs,
  localPath,
  nameFilter,
  printable,
  stemLength,
} from "./files";
import { NO_SELECTION, select } from "./hosts";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import {
  changeLocal,
  deleteLocal,
  type LocalEntry,
  type LocalFolder,
  listLocal,
  localDrives,
  openLocal,
  revealLocal,
  type Settings,
} from "./ipc";
import { Menu, type MenuItem } from "./Menu";
import { DROP_ATTRIBUTE, startPaneDrag } from "./paneDrag";
import { PathBar } from "./PathBar";
import { inField, isTyping, useTypeAhead } from "./typeAhead";

/** Sama dengan FilePanel. */
const ROW = 28;
const EXTRA_ROWS = 10;

type SortKey = "name" | "size" | "modified";

interface Props {
  /** Id panel untuk drag antar panel. */
  dropId: string;
  /** Panel server yang menerima tarikan dari sini. */
  remoteDropId: string;
  openWith: Settings["openWith"];
  /** Bertambah setiap kali isinya mungkin berubah, misalnya setelah unduhan. */
  reload: number;
  onFolder: (path: string | null) => void;
  /** Unggah ke folder yang sedang dibuka di panel server. */
  onUpload: (paths: string[]) => void;
  onNotify: (text: string, options?: { failed?: boolean }) => void;
}

/** Panel file PC di samping panel server (ADR 0014). */
export function LocalPane({ dropId, remoteDropId, openWith, reload, onFolder, onUpload, onNotify }: Props) {
  const t = useMessages();
  const [folder, setFolder] = useState<LocalFolder | null>(null);
  const [drives, setDrives] = useState<string[]>([]);
  const [problem, setProblem] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<{ key: SortKey; descending: boolean }>({ key: "name", descending: false });
  const [selection, setSelection] = useState(NO_SELECTION);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const [editing, setEditing] = useState<{ kind: "newFolder" } | { kind: "rename"; name: string } | null>(null);
  const [editPath, setEditPath] = useState(0);
  const [view, setView] = useState({ top: 0, height: 0 });
  const list = useRef<HTMLDivElement>(null);
  const filterField = useRef<HTMLInputElement>(null);
  const request = useRef(0);
  const shown = useRef<string | null>(null);

  const fail = useCallback((reason: unknown) => onNotify(printable(String(reason)), { failed: true }), [onNotify]);
  const load = useCallback(
    (path: string | null, pick?: string) => {
      const current = ++request.current;
      setProblem(null);
      listLocal(path).then(
        (next) => {
          if (current !== request.current) {
            return;
          }
          const same = next.path === shown.current;
          shown.current = next.path;
          setFolder(next);
          onFolder(next.path);
          setSelection((old) =>
            pick !== undefined
              ? select(NO_SELECTION, [], pick, "only")
              : same
                ? { ...old, ids: old.ids.filter((name) => next.entries.some((entry) => entry.name === name)) }
                : NO_SELECTION,
          );
          if (!same) {
            setQuery("");
            if (list.current) {
              list.current.scrollTop = 0;
            }
          }
        },
        (reason: unknown) => {
          if (current === request.current) {
            setProblem(printable(String(reason)));
          }
        },
      );
    },
    [onFolder],
  );

  useEffect(() => {
    load(null);
    localDrives().then(setDrives, () => setDrives([]));
    return () => onFolder(null);
  }, [load, onFolder]);
  const lastReload = useRef(reload);
  useEffect(() => {
    if (reload !== lastReload.current) {
      lastReload.current = reload;
      load(shown.current);
    }
  }, [reload, load]);

  useEffect(() => {
    const element = list.current;
    if (!element) {
      return;
    }
    const observer = new ResizeObserver(() => setView({ top: element.scrollTop, height: element.clientHeight }));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const rows = useMemo(() => {
    const matches = nameFilter(query);
    const collator = new Intl.Collator(undefined, { numeric: true });
    const direction = sort.descending ? -1 : 1;
    return (folder?.entries ?? [])
      .filter(({ name }) => matches(name))
      .sort((a, b) => {
        const isFolder = a.kind === "directory";
        if (isFolder !== (b.kind === "directory")) {
          return isFolder ? -1 : 1;
        }
        const byName = collator.compare(a.name, b.name);
        const difference = sort.key === "name" ? byName : (a[sort.key] ?? 0) - (b[sort.key] ?? 0);
        return difference * direction || byName;
      });
  }, [folder, query, sort]);
  const order = useMemo(() => rows.map(({ name }) => name), [rows]);
  const chosen = useMemo(() => new Set(selection.ids), [selection.ids]);
  const picked = useMemo(() => rows.filter(({ name }) => chosen.has(name)), [rows, chosen]);
  const cursor = selection.cursor === null ? -1 : order.indexOf(selection.cursor);
  const fileNames = useMemo(
    () => (folder?.entries ?? []).filter(({ kind, link }) => kind === "file" && !link).map(({ name }) => name),
    [folder],
  );
  const fileIcons = useFileIcons(fileNames, openWith);
  const dates = useMemo(() => new Intl.DateTimeFormat(t.locale, { dateStyle: "medium", timeStyle: "short" }), [t]);

  useEffect(() => {
    const element = list.current;
    if (!element || cursor < 0) {
      return;
    }
    if (cursor * ROW < element.scrollTop) {
      element.scrollTop = cursor * ROW;
    } else if ((cursor + 1) * ROW > element.scrollTop + element.clientHeight) {
      element.scrollTop = (cursor + 1) * ROW - element.clientHeight;
    }
  }, [cursor]);

  const pathOf = (name: string) => (folder ? localPath(folder.path, name) : name);
  const upload = (entries: LocalEntry[]) => {
    if (entries.length > 0) {
      onUpload(entries.map(({ name }) => pathOf(name)));
    }
  };
  const open = (entry: LocalEntry) => {
    if (entry.kind === "directory") {
      load(pathOf(entry.name));
    } else {
      openLocal(pathOf(entry.name)).catch(fail);
    }
  };
  const remove = (entries: LocalEntry[]) => {
    if (entries.length === 0) {
      return;
    }
    deleteLocal(entries.map(({ name }) => pathOf(name))).then((done) => {
      if (done) {
        onNotify(t.local.deleted(entries.length));
        load(shown.current);
      }
    }, fail);
  };
  const copyPaths = (paths: string[]) => {
    const text = copyablePaths(paths);
    if (text === null) {
      onNotify(t.files.notCopied, { failed: true });
      return;
    }
    navigator.clipboard.writeText(text).then(() => onNotify(t.files.copied), fail);
  };

  const menuGroups = (): MenuItem[][] => {
    const [first, ...rest] = picked;
    const single = rest.length === 0 ? first : undefined;
    const current = folder?.path;
    const forPicked: MenuItem[] = [];
    const changes: MenuItem[] = [];
    const others: MenuItem[] = [];
    if (single) {
      const isFolder = single.kind === "directory";
      const label = isFolder ? t.files.open : t.files.edit;
      forPicked.push({ icon: isFolder ? "folder-open" : "edit", label, keys: "Enter", run: () => open(single) });
      const rename = () => setEditing({ kind: "rename", name: single.name });
      changes.push({ icon: "file-text", label: t.files.rename, keys: "F2", run: rename });
    }
    if (first) {
      forPicked.push({ icon: "upload", label: t.local.upload, run: () => upload(picked) });
      const copy = () => copyPaths(picked.map(({ name }) => pathOf(name)));
      others.push({ icon: "copy", label: t.files.copyPath, run: copy });
    }
    if (current) {
      const reveal = () => revealLocal(single ? pathOf(single.name) : current).catch(fail);
      forPicked.push({ icon: "open-external", label: t.local.reveal, run: reveal });
    }
    const newFolder = () => setEditing({ kind: "newFolder" });
    changes.push({ icon: "folder-add", label: t.files.newFolder, keys: "F7", run: newFolder });
    if (first) {
      changes.push({ icon: "delete", label: t.local.delete, keys: "Del", danger: true, run: () => remove(picked) });
    }
    others.push({ icon: "refresh", label: t.files.reload, keys: "F5", run: () => load(shown.current) });
    return [forPicked, changes, others];
  };
  const onContextMenu = (event: MouseEvent) => {
    event.preventDefault();
    const row = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-index]") : null;
    const name = row ? order[Number(row.dataset.index)] : undefined;
    if (name === undefined) {
      setSelection(NO_SELECTION);
    } else if (!chosen.has(name)) {
      setSelection(select(selection, order, name, "only"));
    }
    setMenu({ x: event.clientX, y: event.clientY });
  };

  const moveTo = (index: number, extend: boolean) => {
    const name = order[Math.min(Math.max(index, 0), order.length - 1)];
    if (name !== undefined) {
      setSelection(select(selection, order, name, extend ? "range" : "only"));
    }
  };
  const goUp = () => {
    const crumbs = folder ? localCrumbs(folder.path) : [];
    const parent = crumbs[crumbs.length - 2];
    if (parent) {
      load(parent.path, crumbs[crumbs.length - 1]?.name);
    }
  };
  const onListKey = (event: KeyboardEvent) => {
    if (event.ctrlKey && event.code === "KeyA") {
      event.preventDefault();
      setSelection({ ...selection, ids: order });
      return;
    }
    const page = Math.max(1, Math.floor(view.height / ROW) - 1);
    const targets: Record<string, number> = {
      ArrowDown: cursor + 1,
      ArrowUp: cursor - 1,
      PageDown: cursor + page,
      PageUp: cursor - page,
      Home: 0,
      End: order.length - 1,
    };
    const target = targets[event.key];
    if (target !== undefined) {
      event.preventDefault();
      moveTo(target, event.shiftKey);
    } else if (event.key === "Enter") {
      event.preventDefault();
      const entry = rows[cursor];
      if (entry) {
        open(entry);
      }
    } else if (event.key === "Backspace") {
      event.preventDefault();
      goUp();
    } else if (event.key === "Delete") {
      remove(picked);
    } else if (event.key === "F2" && picked.length === 1 && picked[0]) {
      setEditing({ kind: "rename", name: picked[0].name });
    }
  };
  const typeAhead = useTypeAhead(order, (index) => moveTo(index, false));
  /**
   * Untuk seluruh panel PC. Shortcut panel server di sekitarnya tidak boleh ikut jalan, tetapi shortcut aplikasi seperti
   * Ctrl+Shift+F tetap diteruskan.
   */
  const onPaneKey = (event: KeyboardEvent) => {
    const ctrl = event.ctrlKey && !event.shiftKey && !event.altKey;
    let handled = true;
    if (isTyping(event) && !inField(event) && typeAhead.type(event.key, event.timeStamp)) {
      list.current?.focus();
    } else if (event.key === "F7") {
      setEditing({ kind: "newFolder" });
    } else if (event.key === "F5") {
      load(shown.current);
    } else if (ctrl && event.code === "KeyL") {
      setEditPath((count) => count + 1);
    } else if (ctrl && event.code === "KeyF") {
      filterField.current?.select();
    } else if (ctrl && event.code === "KeyD") {
      // Bookmark folder PC belum ada; jangan sampai menandai folder server.
    } else {
      handled = false;
    }
    if (handled) {
      event.preventDefault();
      event.stopPropagation();
    }
  };

  const firstRow = Math.max(0, Math.floor(view.top / ROW) - EXTRA_ROWS);
  const lastRow = Math.ceil((view.top + view.height) / ROW) + EXTRA_ROWS;
  const drive = folder ? (localCrumbs(folder.path)[0]?.path ?? "") : "";
  let notice: string | null = null;
  if (folder?.protected) {
    notice = t.local.protected;
  } else if (folder && rows.length === 0) {
    notice = folder.entries.length === 0 ? t.files.empty : t.files.noMatch;
  }

  return (
    <section
      className="file-side local-side"
      aria-label={t.local.title}
      onKeyDown={onPaneKey}
      {...{ [DROP_ATTRIBUTE]: dropId }}
    >
      <div className="file-tools">
        <select
          className="field local-drive"
          aria-label={t.local.drive}
          data-tip={t.local.drive}
          value={drives.includes(drive) ? drive : ""}
          onChange={(event) => load(event.target.value)}
        >
          {!drives.includes(drive) && <option value="">{drive}</option>}
          {drives.map((name) => (
            <option key={name} value={name}>
              {name.replace(/\\$/, "")}
            </option>
          ))}
        </select>
        <button type="button" className="plain" aria-label={t.files.up} data-tip={t.files.up} onClick={goUp}>
          <Icon name="folder-up" />
        </button>
        <button
          type="button"
          className="plain"
          aria-label={t.local.home}
          data-tip={t.local.home}
          onClick={() => load("~")}
        >
          <Icon name="home" />
        </button>
        <PathBar
          path={folder?.path ?? null}
          disabled={false}
          editRequest={editPath}
          split={localCrumbs}
          resolve={(current, typed) => (current ? localPath(current, typed) : typed.trim() || null)}
          onOpen={(path) => load(path)}
          onDone={() => list.current?.focus()}
        />
        <button
          type="button"
          className="plain"
          aria-label={t.files.refresh}
          data-tip={t.files.refresh}
          onClick={() => load(shown.current)}
        >
          <Icon name="refresh" />
        </button>
      </div>
      <div className="file-tools file-actions">
        <input
          ref={filterField}
          className="field"
          type="search"
          aria-label={t.files.filter}
          placeholder={t.files.filter}
          spellCheck={false}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        <button
          type="button"
          className="button"
          aria-label={t.local.upload}
          data-tip={t.local.uploadTip}
          disabled={picked.length === 0}
          onClick={() => upload(picked)}
        >
          <Icon name="upload" />
          <span>{t.files.upload}</span>
        </button>
      </div>
      {problem && (
        <p className="file-message" role="alert">
          {problem}
        </p>
      )}
      <div className="file-table" style={{ "--file-grid": "16px minmax(0, 1fr) 5.5em 11em" } as CSSProperties}>
        {typeAhead.text && (
          <span className="type-ahead" aria-live="polite">
            {typeAhead.text}
          </span>
        )}
        <div className="file-row file-head">
          {(["name", "size", "modified"] as SortKey[]).map((key) => (
            <button
              key={key}
              type="button"
              className={`file-${key}`}
              aria-pressed={sort.key === key}
              onClick={() => setSort({ key, descending: sort.key === key && !sort.descending })}
            >
              {t.files.columns[key]}
              {sort.key === key && (
                <Icon name="chevron-down" size={12} className={sort.descending ? undefined : "flip"} />
              )}
            </button>
          ))}
        </div>
        <div
          ref={list}
          className="file-list"
          role="listbox"
          aria-multiselectable="true"
          aria-label={t.local.title}
          tabIndex={0}
          onKeyDown={onListKey}
          onContextMenu={onContextMenu}
          onScroll={({ currentTarget }) =>
            setView({ top: currentTarget.scrollTop, height: currentTarget.clientHeight })
          }
        >
          {notice && <p className="muted">{notice}</p>}
          <div className="file-rows" style={{ height: rows.length * ROW }}>
            {rows.slice(firstRow, lastRow).map((entry, offset) => {
              const index = firstRow + offset;
              const extension = entry.kind === "file" && !entry.link ? iconExtension(entry.name) : null;
              const image = extension === null ? undefined : fileIcons.get(iconKey(openWith, extension));
              return (
                <div
                  key={entry.name}
                  className="file-row"
                  role="option"
                  aria-selected={chosen.has(entry.name)}
                  data-index={index}
                  data-cursor={index === cursor || undefined}
                  data-hidden={entry.hidden || undefined}
                  data-tip={printable(entry.name)}
                  style={{ top: index * ROW }}
                  onClick={(event) => {
                    const mode = event.shiftKey ? "range" : event.ctrlKey ? "toggle" : "only";
                    setSelection(select(selection, order, entry.name, mode));
                  }}
                  onDoubleClick={() => open(entry)}
                  onPointerDown={(event) => {
                    const dragged = chosen.has(entry.name) ? picked : [entry];
                    const label = dragged.length === 1 ? printable(entry.name) : t.files.items(dragged.length);
                    startPaneDrag(event, dropId, label, (target) => {
                      if (target === remoteDropId) {
                        upload(dragged);
                      }
                    });
                  }}
                >
                  {image ? (
                    <img className="icon file-icon" src={image} alt="" width={16} height={16} draggable={false} />
                  ) : (
                    <Icon name={entry.kind === "directory" ? "folder" : entry.link ? "symlink" : "file"} />
                  )}
                  <span>{printable(entry.name)}</span>
                  <span className="file-size">{entry.kind === "file" && formatSize(entry.size, t.locale)}</span>
                  <span className="file-modified">
                    {entry.modified !== null && dates.format(entry.modified * 1000)}
                  </span>
                </div>
              );
            })}
          </div>
        </div>
      </div>
      <div className="file-status muted">
        <span>{folder && t.files.count(rows.length, folder.entries.length)}</span>
        <span>{picked.length > 0 && t.files.selected(picked.length)}</span>
      </div>
      {menu && (
        <Menu
          label={t.local.title}
          groups={menuGroups()}
          at={menu}
          onClose={() => {
            setMenu(null);
            list.current?.focus();
          }}
        />
      )}
      {editing && folder && (
        <FileFieldDialog
          title={editing.kind === "rename" ? t.files.renameTitle : t.files.newFolderTitle}
          label={
            editing.kind === "rename"
              ? t.files.renameLabel(printable(editing.name))
              : t.files.newFolderLabel(printable(folder.path))
          }
          accept={editing.kind === "rename" ? t.common.save : t.files.create}
          initial={editing.kind === "rename" ? editing.name : ""}
          selected={editing.kind === "rename" ? stemLength(editing.name) : undefined}
          valid={(name) => isNewName(name) && (editing.kind !== "rename" || name !== editing.name)}
          onSubmit={async (name) => {
            const change =
              editing.kind === "rename"
                ? ({ kind: "rename", path: pathOf(editing.name), name } as const)
                : ({ kind: "makeDirectory", directory: folder.path, name } as const);
            await changeLocal(change);
            forgetFileIcons();
            load(shown.current, name);
          }}
          onClose={() => setEditing(null)}
        />
      )}
    </section>
  );
}
