import { type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";
import { closeOnEscape } from "./dialogs";
import { NO_SELECTION, select } from "./hosts";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import { type Host, type KnownHost, listKnownHosts, openKnownHostsFolder, removeKnownHosts } from "./ipc";
import { matchesKnownHost } from "./knownHosts";

interface Props {
  /** Hanya host key yang berlaku untuk host ini. `null` = semuanya. */
  host: Host | null;
  onClose: () => void;
}

/** Host key yang dipercaya. Menghapusnya dikonfirmasi Rust lewat dialog native. */
export function KnownHostsDialog({ host, onClose }: Props) {
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const searchField = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const [entries, setEntries] = useState<KnownHost[] | null>(null);
  const [query, setQuery] = useState("");
  /** Id-nya isi baris di known_hosts. */
  const [selection, setSelection] = useState(NO_SELECTION);
  const [removing, setRemoving] = useState(false);
  const [message, setMessage] = useState<{ text: string; failed: boolean } | null>(null);

  const fail = useCallback((reason: unknown) => setMessage({ text: String(reason), failed: true }), []);
  const hostId = host?.id ?? null;
  const load = useCallback(() => listKnownHosts(hostId).then(setEntries, fail), [hostId, fail]);

  useEffect(() => {
    dialog.current?.showModal();
    searchField.current?.focus();
    void load();
  }, [load]);

  const shown = (entries ?? []).filter((entry) => matchesKnownHost(entry, query));
  const order = shown.map(({ line }) => line);
  // Yang tersembunyi karena pencarian tidak ikut dihapus.
  const picked = order.filter((line) => selection.ids.includes(line));
  const cursor = selection.cursor === null ? -1 : order.indexOf(selection.cursor);

  useEffect(() => {
    list.current?.querySelector("[data-cursor]")?.scrollIntoView({ block: "nearest" });
  }, [cursor]);

  const remove = () => {
    if (picked.length === 0 || removing) {
      return;
    }
    setRemoving(true);
    setMessage(null);
    removeKnownHosts(picked)
      .then((removed) => {
        if (removed === null) {
          return undefined;
        }
        setSelection(NO_SELECTION);
        setMessage({ text: t.knownHosts.removed(removed), failed: false });
        return load();
      })
      .catch(fail)
      .finally(() => {
        setRemoving(false);
        list.current?.focus();
      });
  };

  const escape = closeOnEscape(() => dialog.current?.close());
  const onKey = (event: KeyboardEvent) => {
    // Dialog ini bisa dibuka dari dalam Kelola host, yang punya shortcut sendiri.
    event.stopPropagation();
    escape.onKeyDown(event);
    if (event.ctrlKey && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "f") {
      event.preventDefault();
      searchField.current?.select();
    }
  };
  const onListKey = (event: KeyboardEvent) => {
    const targets: Record<string, number> = {
      ArrowUp: Math.max(cursor - 1, 0),
      ArrowDown: Math.min(cursor + 1, order.length - 1),
      Home: 0,
      End: order.length - 1,
    };
    const line = order[targets[event.key] ?? -1];
    if (line !== undefined) {
      event.preventDefault();
      setSelection(select(selection, order, line, event.shiftKey ? "range" : "only"));
    } else if (event.key === "Delete") {
      remove();
    } else if (event.ctrlKey && event.key.toLowerCase() === "a") {
      event.preventDefault();
      setSelection({ ...selection, ids: order });
    }
  };

  const empty = entries?.length ? t.knownHosts.noMatch : host ? t.knownHosts.emptyFor(host.name) : t.knownHosts.empty;

  return (
    <dialog
      ref={dialog}
      className="modal known-hosts"
      aria-label={t.knownHosts.title}
      tabIndex={escape.tabIndex}
      onKeyDown={onKey}
      onClose={(event) => {
        // React meneruskan event ini ke dialog yang membukanya, yang akan ikut tertutup.
        event.stopPropagation();
        onClose();
      }}
    >
      <h1>{host ? t.knownHosts.titleFor(host.name) : t.knownHosts.title}</h1>
      <p className="muted">{t.knownHosts.intro}</p>
      <input
        ref={searchField}
        className="field"
        type="search"
        placeholder={t.knownHosts.search}
        aria-label={t.knownHosts.search}
        spellCheck={false}
        value={query}
        onChange={(event) => setQuery(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "ArrowDown" || event.key === "Enter") {
            event.preventDefault();
            list.current?.focus();
          } else if (event.key === "Escape" && query) {
            // Esc pertama hanya mengosongkan pencarian.
            event.preventDefault();
            setQuery("");
          }
        }}
      />
      <div className="known-host-table">
        <div className="known-host-row known-host-head" aria-hidden="true">
          <span>{t.knownHosts.columnHost}</span>
          <span>{t.knownHosts.columnType}</span>
          <span>{t.knownHosts.columnFingerprint}</span>
        </div>
        <div
          ref={list}
          className="known-host-list"
          role="listbox"
          aria-multiselectable="true"
          aria-label={t.knownHosts.title}
          tabIndex={0}
          onKeyDown={onListKey}
        >
          {shown.map((entry, index) => {
            const name = entry.hosts ?? t.knownHosts.hashed;
            return (
              <div
                key={entry.line}
                className="known-host-row"
                role="option"
                aria-selected={selection.ids.includes(entry.line)}
                data-cursor={index === cursor || undefined}
                onClick={(event) => {
                  const mode = event.shiftKey ? "range" : event.ctrlKey ? "toggle" : "only";
                  setSelection(select(selection, order, entry.line, mode));
                }}
              >
                <span data-tip={name}>
                  {entry.marker && <strong>{entry.marker} </strong>}
                  {name}
                </span>
                <span>{entry.algorithm}</span>
                <span className="known-host-fingerprint">{entry.fingerprint}</span>
              </div>
            );
          })}
          {entries && shown.length === 0 && <p className="muted">{empty}</p>}
        </div>
      </div>
      {message && (
        <p className="known-host-message" role={message.failed ? "alert" : "status"}>
          {message.text}
        </p>
      )}
      <div className="form-actions">
        <button
          type="button"
          className="button danger"
          data-tip="Del"
          disabled={picked.length === 0 || removing}
          onClick={remove}
        >
          <Icon name="delete" />
          {t.knownHosts.remove(picked.length)}
        </button>
        <button type="button" className="button" onClick={() => void openKnownHostsFolder().catch(fail)}>
          <Icon name="folder-open" />
          {t.knownHosts.openFolder}
        </button>
        <button type="button" className="button cancel" onClick={() => dialog.current?.close()}>
          {t.common.close}
        </button>
      </div>
    </dialog>
  );
}
