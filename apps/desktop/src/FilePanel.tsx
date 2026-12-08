import { type KeyboardEvent, type MouseEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  baseName,
  childPath,
  formatMode,
  formatSize,
  nameFilter,
  parentPath,
  printable,
  type Sort,
  type SortKey,
  sortEntries,
  typedPath,
} from "./files";
import { NO_SELECTION, select } from "./hosts";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import {
  cancelTransfer,
  downloadFiles,
  listFolder,
  type RemoteEntry,
  type RemoteFolder,
  type TransferProgress,
} from "./ipc";

/** Tinggi baris di styles.css. Tetap, supaya folder berisi puluhan ribu file cukup menggambar yang terlihat. */
const ROW = 28;
const EXTRA_ROWS = 10;
/** Sama dengan batas di Rust. */
const WIDTH = { min: 260, max: 1200 };
/** Milidetik antar huruf saat mengetik nama untuk melompat ke barisnya. */
const TYPE_AHEAD = 800;
const SKIPPED_SHOWN = 5;
const COLUMNS: SortKey[] = ["name", "size", "modified", "mode"];

interface Transfer {
  id: number;
  name: string;
  progress: TransferProgress;
}

interface Props {
  tab: number;
  hostName: string;
  connected: boolean;
  /** Panel tab lain tetap hidup, supaya foldernya tidak berubah dan unduhannya tetap terlihat. */
  visible: boolean;
  width: number;
  onWidth: (width: number) => void;
  onClose: () => void;
  onNotify: (text: string, options?: { failed?: boolean; keep?: boolean }) => void;
}

const clampWidth = (value: number) => Math.round(Math.min(WIDTH.max, Math.max(WIDTH.min, value)));

export function FilePanel({ tab, hostName, connected, visible, width, onWidth, onClose, onNotify }: Props) {
  const t = useMessages();
  const [folder, setFolder] = useState<RemoteFolder | null>(null);
  const [loading, setLoading] = useState(false);
  const [problem, setProblem] = useState<{ message: string; path: string | null } | null>(null);
  const [typed, setTyped] = useState("");
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<Sort>({ key: "name", descending: false });
  /** Id-nya nama file. */
  const [selection, setSelection] = useState(NO_SELECTION);
  const [transfers, setTransfers] = useState<Transfer[]>([]);
  const [view, setView] = useState({ top: 0, height: 0 });
  /** Lebar selama garisnya ditarik; disimpan setelah dilepas. */
  const [dragged, setDragged] = useState<number | null>(null);
  /** Sama dengan `dragged`, tetapi sudah benar sebelum render berikutnya: gerakan terakhir bisa langsung disusul lepas. */
  const lastWidth = useRef<number | null>(null);
  const drag = (next: number | null) => {
    lastWidth.current = next;
    setDragged(next);
  };
  const list = useRef<HTMLDivElement>(null);
  const filterField = useRef<HTMLInputElement>(null);
  const request = useRef(0);
  const nextTransfer = useRef(1);
  const shownPath = useRef<string | null>(null);
  const ahead = useRef({ text: "", at: 0 });

  const load = useCallback(
    (path: string | null) => {
      // Hanya jawaban untuk permintaan terakhir yang dipakai.
      const current = ++request.current;
      setLoading(true);
      setProblem(null);
      const show = (next: RemoteFolder) => {
        const previous = shownPath.current;
        shownPath.current = next.path;
        setFolder(next);
        setTyped(next.path);
        if (next.path === previous) {
          const names = new Set(next.entries.map(({ name }) => name));
          setSelection((old) => ({ ...old, ids: old.ids.filter((name) => names.has(name)) }));
          return;
        }
        setQuery("");
        // Naik satu folder: yang baru ditinggalkan langsung terpilih.
        const wentUp = previous !== null && previous !== "/" && parentPath(previous) === next.path;
        setSelection(wentUp ? select(NO_SELECTION, [], baseName(previous), "only") : NO_SELECTION);
        if (list.current) {
          list.current.scrollTop = 0;
        }
      };
      listFolder(tab, path)
        .then(
          (next) => {
            if (current === request.current) {
              show(next);
            }
          },
          (reason: unknown) => {
            if (current === request.current) {
              setProblem({ message: String(reason), path });
            }
          },
        )
        .finally(() => {
          if (current === request.current) {
            setLoading(false);
          }
        });
    },
    [tab],
  );

  // Dimuat saat pertama dibuka dan setiap kali tersambung lagi, bukan setiap kali panelnya ditampilkan.
  const loaded = useRef(false);
  useEffect(() => {
    if (!connected) {
      loaded.current = false;
      request.current++;
      setLoading(false);
      setProblem(null);
    } else if (visible && !loaded.current) {
      loaded.current = true;
      load(shownPath.current);
    }
  }, [connected, visible, load]);

  useEffect(() => {
    const element = list.current;
    if (!element) {
      return;
    }
    const observer = new ResizeObserver(() => {
      setView({ top: element.scrollTop, height: element.clientHeight });
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const rows = useMemo(() => {
    const matches = nameFilter(query);
    return sortEntries(
      (folder?.entries ?? []).filter(({ name }) => matches(name)),
      sort,
    );
  }, [folder, query, sort]);
  const order = useMemo(() => rows.map(({ name }) => name), [rows]);
  const chosen = useMemo(() => new Set(selection.ids), [selection.ids]);
  // Yang tersembunyi karena disaring tidak ikut diunduh.
  const picked = useMemo(() => rows.filter(({ name }) => chosen.has(name)), [rows, chosen]);
  const dates = useMemo(
    () => new Intl.DateTimeFormat(t.locale, { dateStyle: "medium", timeStyle: "short" }),
    [t],
  );
  const cursor = useMemo(
    () => (selection.cursor === null ? -1 : order.indexOf(selection.cursor)),
    [order, selection.cursor],
  );

  // Baris di luar layar tidak digambar, jadi scrollIntoView tidak bisa dipakai.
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
  }, [cursor, folder]);

  const usable = connected && folder !== null;
  const goUp = () => {
    if (usable && folder.path !== "/") {
      load(parentPath(folder.path));
    }
  };
  const refresh = () => {
    if (connected) {
      load(shownPath.current);
    }
  };

  const download = (entries: RemoteEntry[]) => {
    const [first] = entries;
    if (!usable || !first) {
      return;
    }
    const id = nextTransfer.current++;
    const name = entries.length === 1 ? printable(first.name) : t.files.items(entries.length);
    const onProgress = (progress: TransferProgress) => {
      const next = { id, name, progress };
      setTransfers((existing) =>
        existing.some((transfer) => transfer.id === id)
          ? existing.map((transfer) => (transfer.id === id ? next : transfer))
          : [...existing, next],
      );
    };
    const paths = entries.map((entry) => childPath(folder.path, entry.name));
    downloadFiles(tab, id, paths, onProgress)
      .then(
        (result) => {
          if (!result) {
            return;
          }
          const done = t.files.done(result.files, formatSize(result.bytes, t.locale), result.folder);
          if (result.skippedCount === 0) {
            onNotify(done);
          } else {
            const names = result.skipped.slice(0, SKIPPED_SHOWN).map(printable);
            onNotify(`${done}. ${t.files.skipped(result.skippedCount, names)}`, { keep: true });
          }
        },
        (reason: unknown) => onNotify(t.files.failed(name, printable(String(reason))), { failed: true }),
      )
      .finally(() => setTransfers((existing) => existing.filter((transfer) => transfer.id !== id)));
  };

  const open = (entry: RemoteEntry) => {
    if (usable && entry.kind === "directory") {
      load(childPath(folder.path, entry.name));
    } else {
      download([entry]);
    }
  };

  const moveTo = (index: number, extend: boolean) => {
    const name = order[Math.min(Math.max(index, 0), order.length - 1)];
    if (name !== undefined) {
      setSelection(select(selection, order, name, extend ? "range" : "only"));
    }
  };
  const onListKey = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.altKey || event.metaKey) {
      if (event.ctrlKey && !event.altKey && !event.shiftKey && event.code === "KeyA") {
        event.preventDefault();
        setSelection({ ...selection, ids: order });
      }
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
      if (picked.length > 1) {
        download(picked);
      } else if (entry) {
        open(entry);
      }
    } else if (event.key === "Backspace") {
      event.preventDefault();
      goUp();
    } else if (event.key === "Escape") {
      setQuery("");
    } else if (event.key.length === 1) {
      event.preventDefault();
      const recent = event.timeStamp - ahead.current.at < TYPE_AHEAD;
      const text = (recent ? ahead.current.text : "") + event.key.toLowerCase();
      ahead.current = { text, at: event.timeStamp };
      const index = order.findIndex((name) => name.toLowerCase().startsWith(text));
      if (index >= 0) {
        moveTo(index, false);
      }
    }
  };
  const onPanelKey = (event: KeyboardEvent) => {
    if (event.key === "F5") {
      event.preventDefault();
      refresh();
    } else if (event.ctrlKey && !event.shiftKey && !event.altKey && event.code === "KeyF") {
      event.preventDefault();
      filterField.current?.select();
    }
  };
  const onRowClick = (event: MouseEvent, name: string) => {
    const mode = event.shiftKey ? "range" : event.ctrlKey ? "toggle" : "only";
    setSelection(select(selection, order, name, mode));
  };

  const firstRow = Math.max(0, Math.floor(view.top / ROW) - EXTRA_ROWS);
  const lastRow = Math.ceil((view.top + view.height) / ROW) + EXTRA_ROWS;
  const rowId = (index: number) => `file-${tab}-${index}`;
  let notice: string | null = null;
  if (!connected) {
    notice = t.files.offline;
  } else if (folder && rows.length === 0) {
    notice = folder.entries.length === 0 ? t.files.empty : t.files.noMatch;
  }

  return (
    <aside
      className="file-panel"
      hidden={!visible}
      style={{ width: dragged ?? width }}
      aria-label={t.files.title(hostName)}
      onKeyDown={onPanelKey}
    >
      <div
        className="file-resize"
        role="separator"
        aria-orientation="vertical"
        aria-label={t.files.resize}
        aria-valuemin={WIDTH.min}
        aria-valuemax={WIDTH.max}
        aria-valuenow={dragged ?? width}
        tabIndex={0}
        onPointerDown={(event) => {
          event.currentTarget.setPointerCapture(event.pointerId);
          // Yang tampil bisa lebih sempit dari yang tersimpan, kalau window-nya kecil.
          drag(clampWidth(event.currentTarget.parentElement?.offsetWidth ?? width));
        }}
        onPointerMove={(event) => {
          const right = event.currentTarget.parentElement?.getBoundingClientRect().right;
          if (lastWidth.current !== null && right !== undefined) {
            drag(clampWidth(right - event.clientX));
          }
        }}
        onLostPointerCapture={() => {
          if (lastWidth.current !== null) {
            onWidth(lastWidth.current);
            drag(null);
          }
        }}
        onKeyDown={(event) => {
          if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
            event.preventDefault();
            onWidth(clampWidth(width + (event.key === "ArrowLeft" ? 20 : -20)));
          }
        }}
      />
      <form
        className="file-tools"
        onSubmit={(event) => {
          event.preventDefault();
          if (connected) {
            load(folder ? typedPath(folder.path, typed) : typed.trim() || null);
            list.current?.focus();
          }
        }}
      >
        <button
          type="button"
          className="plain"
          aria-label={t.files.up}
          data-tip={t.files.up}
          disabled={!usable || folder.path === "/"}
          onClick={goUp}
        >
          <Icon name="folder-up" />
        </button>
        <button
          type="button"
          className="plain file-home"
          aria-label={t.files.home}
          data-tip={t.files.home}
          disabled={!connected}
          onClick={() => load("~")}
        >
          ~
        </button>
        <input
          className="field file-path"
          aria-label={t.files.path}
          placeholder={t.files.path}
          spellCheck={false}
          autoComplete="off"
          disabled={!connected}
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              setTyped(folder?.path ?? "");
              list.current?.focus();
            }
          }}
        />
        <button
          type="button"
          className="plain"
          aria-label={t.files.refresh}
          data-tip={t.files.refresh}
          disabled={!connected}
          onClick={refresh}
        >
          <Icon name="refresh" />
        </button>
        <button type="button" className="plain" aria-label={t.files.close} data-tip={t.files.close} onClick={onClose}>
          <Icon name="close" />
        </button>
      </form>
      <div className="file-tools file-actions">
        <input
          ref={filterField}
          className="field"
          type="search"
          aria-label={t.files.filter}
          placeholder={t.files.filter}
          data-tip={t.files.filterTip}
          spellCheck={false}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" || event.key === "ArrowDown") {
              event.preventDefault();
              list.current?.focus();
              moveTo(Math.max(cursor, 0), false);
            } else if (event.key === "Escape" && !query) {
              list.current?.focus();
            }
          }}
        />
        <button
          type="button"
          className="button"
          data-tip={t.files.downloadTip}
          disabled={!usable || picked.length === 0}
          onClick={() => download(picked)}
        >
          <Icon name="download" />
          {t.files.download}
        </button>
      </div>
      {problem && (
        <p className="file-message" role="alert">
          {printable(problem.message)}
          <button type="button" className="button" onClick={() => load(problem.path)}>
            {t.files.retry}
          </button>
        </p>
      )}
      {folder?.truncated && <p className="file-message">{t.files.truncated(folder.entries.length)}</p>}
      <div className="file-table">
        <div className="file-row file-head">
          {COLUMNS.map((key) => (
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
          aria-label={t.files.list}
          aria-busy={loading}
          aria-activedescendant={cursor >= firstRow && cursor < lastRow ? rowId(cursor) : undefined}
          tabIndex={0}
          onKeyDown={onListKey}
          onScroll={({ currentTarget }) =>
            setView({ top: currentTarget.scrollTop, height: currentTarget.clientHeight })
          }
        >
          {notice && <p className="muted">{notice}</p>}
          <div className="file-rows" style={{ height: rows.length * ROW }}>
            {rows.slice(firstRow, lastRow).map((entry, offset) => {
              const index = firstRow + offset;
              const name = printable(entry.name);
              const mode = entry.mode === null ? "" : formatMode(entry.mode);
              const owner = [entry.owner, entry.group].filter(Boolean).map(printable).join(":");
              const details = [name, `${mode} ${owner}`.trim(), entry.link && t.files.link];
              return (
                <div
                  key={index}
                  id={rowId(index)}
                  className="file-row"
                  role="option"
                  aria-selected={chosen.has(entry.name)}
                  aria-posinset={index + 1}
                  aria-setsize={rows.length}
                  data-cursor={index === cursor || undefined}
                  data-tip={details.filter(Boolean).join("\n")}
                  style={{ top: index * ROW }}
                  onClick={(event) => onRowClick(event, entry.name)}
                  onDoubleClick={() => open(entry)}
                >
                  <Icon name={entry.kind === "directory" ? "folder" : entry.link ? "symlink" : "file"} />
                  <span>{name}</span>
                  <span className="file-size">{entry.kind === "file" && formatSize(entry.size, t.locale)}</span>
                  <span className="file-modified">
                    {entry.modified !== null && dates.format(entry.modified * 1000)}
                  </span>
                  <span className="file-mode">{mode}</span>
                </div>
              );
            })}
          </div>
        </div>
      </div>
      {transfers.length > 0 && (
        <ul className="transfers" aria-label={t.files.transfers}>
          {transfers.map(({ id, name, progress }) => (
            <li key={id}>
              <span className="transfer-name">{name}</span>
              <span className="muted">
                {progress.kind === "copying"
                  ? t.files.copying(formatSize(progress.done, t.locale), formatSize(progress.total, t.locale))
                  : t.files[progress.kind]}
              </span>
              <button
                type="button"
                className="plain"
                aria-label={t.files.cancel(name)}
                data-tip={t.files.cancel(name)}
                onClick={() => {
                  cancelTransfer(tab, id).catch((reason: unknown) => onNotify(String(reason), { failed: true }));
                }}
              >
                <Icon name="close" size={14} />
              </button>
              {/* Selalu dengan nilai: tanpa nilai, browser menjalankan animasi terus-menerus. */}
              <progress
                aria-label={name}
                max={progress.kind === "copying" ? Math.max(progress.total, progress.done, 1) : 1}
                value={progress.kind === "copying" ? progress.done : 0}
              />
            </li>
          ))}
        </ul>
      )}
      <div className="file-status muted">
        <span>{folder && t.files.count(rows.length, folder.entries.length)}</span>
        <span role="status">{loading ? t.files.loading : picked.length > 0 && t.files.selected(picked.length)}</span>
      </div>
    </aside>
  );
}
