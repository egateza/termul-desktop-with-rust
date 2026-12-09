import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import { ConfirmDialog } from "./ConfirmDialog";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import {
  type SnippetCorner,
  copySnippet,
  sendSnippet,
  type SnippetConfirm,
  type SnippetUsed,
  snippetsForTab,
  type TabSnippet,
  type TabSnippets,
} from "./ipc";
import { useShortcut } from "./ShortcutsContext";
import { comboOf } from "./shortcuts";
import { lineCount, matchesSnippet, snippetSections } from "./snippets";

interface Props {
  tab: number;
  /** Sudut tombol snippet; menu dibuka di dekatnya. Tanpa tombol, menu di kanan atas. */
  corner?: SnippetCorner;
  /** Shell sedang meminta bracketed paste; dibaca saat snippet dikirim. */
  bracketedPaste: () => boolean;
  onNotify: (text: string) => void;
  onError: (reason: unknown) => void;
  onManage: () => void;
  /** Fokus kembali ke terminal. */
  onClose: () => void;
}

type Action = "paste" | "copy";

/** Snippet yang sedang dibuka untuk diisi variabelnya. */
interface Open {
  snippet: TabSnippet;
  values: Record<string, string>;
}

/**
 * Menu snippet di atas terminal, seperti versi Java: hanya snippet untuk host tab ini, per kelompok, dengan pencarian.
 * Snippet tanpa variabel langsung ditempel. Rust yang memutuskan perlu konfirmasi atau tidak, lalu mengirimnya ke shell.
 */
export function SnippetMenu({ tab, corner, bracketedPaste, onNotify, onError, onManage, onClose }: Props) {
  const t = useMessages();
  const s = t.snippets;
  const manageKey = useShortcut("openSnippets");
  const menuKey = useShortcut("snippetMenu");
  const [data, setData] = useState<TabSnippets | null>(null);
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(0);
  const [open, setOpen] = useState<Open | null>(null);
  const [confirm, setConfirm] = useState<{ action: Action; open: Open; detail: SnippetConfirm } | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const list = useRef<HTMLDivElement>(null);

  useEffect(() => {
    snippetsForTab(tab).then(setData, (reason: unknown) => setProblem(String(reason)));
  }, [tab]);

  const sections = useMemo(
    () =>
      snippetSections(
        (data?.snippets ?? []).filter((snippet) => matchesSnippet(snippet, query)),
        data?.categories ?? [],
        { favorites: s.favorites, uncategorized: s.uncategorized },
      ),
    [data, query, s],
  );
  const order = sections.flatMap(({ items }) => items);
  const active = order[Math.min(cursor, order.length - 1)];

  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }, [cursor, query]);

  const finish = (used: SnippetUsed, action: Action, target: Open) => {
    if (used.kind === "confirm") {
      setConfirm({ action, open: target, detail: used });
    } else if (used.kind === "copied") {
      navigator.clipboard.writeText(used.text).then(() => {
        onNotify(s.copied);
        onClose();
      }, onError);
    } else {
      onClose();
    }
  };
  const use = (action: Action, target: Open, confirmed = false) => {
    setBusy(true);
    setProblem(null);
    const { id } = target.snippet;
    const used =
      action === "paste"
        ? sendSnippet(tab, id, target.values, bracketedPaste(), confirmed)
        : copySnippet(id, target.values, confirmed);
    used
      .then((result) => finish(result, action, target), (reason: unknown) => setProblem(String(reason)))
      .finally(() => setBusy(false));
  };
  /** Snippet berbahaya dan yang punya variabel dibuka dulu; yang lain langsung dipakai. */
  const choose = (snippet: TabSnippet, action: Action) => {
    const target = { snippet, values: snippet.values };
    if (snippet.variableNames.length > 0 || snippet.danger) {
      setOpen(target);
    } else {
      use(action, target);
    }
  };

  const onListKey = (event: KeyboardEvent) => {
    const moves: Record<string, number> = {
      ArrowUp: cursor - 1,
      ArrowDown: cursor + 1,
      PageUp: cursor - 8,
      PageDown: cursor + 8,
    };
    const next = moves[event.key];
    if (next !== undefined) {
      event.preventDefault();
      setCursor(Math.max(0, Math.min(order.length - 1, next)));
    } else if (event.key === "Enter" && active) {
      event.preventDefault();
      choose(active, "paste");
    } else if (event.ctrlKey && event.key.toLowerCase() === "c" && active && !window.getSelection()?.toString()) {
      event.preventDefault();
      choose(active, "copy");
    }
  };
  const onKey = (event: KeyboardEvent) => {
    // Shortcut yang membuka menu ini juga menutupnya, kecuali selagi konfirmasi ditanyakan.
    if (menuKey && !confirm && !event.repeat && comboOf(event.nativeEvent) === menuKey) {
      event.preventDefault();
      event.stopPropagation();
      onClose();
      return;
    }
    if (event.key === "Escape" && !event.defaultPrevented) {
      event.preventDefault();
      event.stopPropagation();
      if (open) {
        setOpen(null);
      } else {
        onClose();
      }
    }
  };

  const detail = (target: Open) => {
    const { snippet } = target;
    const runs = snippet.enter ? s.run : s.paste;
    return (
      <form
        className="snippet-open"
        onSubmit={(event) => {
          event.preventDefault();
          use("paste", target);
        }}
      >
        <strong>{snippet.title}</strong>
        <pre className="snippet-command">{snippet.command}</pre>
        {snippet.danger && (
          <p className="snippet-danger">
            {snippet.danger.kind === "pattern" ? s.dangerPattern(snippet.danger.pattern) : s.dangerMarked}
          </p>
        )}
        {snippet.variableNames.length > 0 && (
          <fieldset>
            <legend>{s.variables}</legend>
            {snippet.variableNames.map((name, index) => (
              <label key={name}>
                <code>{name}</code>
                <input
                  className="field"
                  autoFocus={index === 0}
                  spellCheck={false}
                  autoComplete="off"
                  maxLength={500}
                  value={target.values[name] ?? ""}
                  onChange={(event) =>
                    setOpen({ snippet, values: { ...target.values, [name]: event.target.value } })
                  }
                />
              </label>
            ))}
          </fieldset>
        )}
        {problem && <p role="alert">{problem}</p>}
        <div className="form-actions">
          <button type="button" className="button" onClick={() => setOpen(null)}>
            {s.back}
          </button>
          <button type="button" className="button" disabled={busy} onClick={() => use("copy", target)}>
            <Icon name="copy" />
            {s.copy}
          </button>
          <button
            type="submit"
            className={snippet.danger ? "button danger" : "button primary"}
            autoFocus={snippet.variableNames.length === 0}
            disabled={busy}
          >
            <Icon name="terminal" />
            {runs}
          </button>
        </div>
      </form>
    );
  };

  const empty = (data?.snippets.length ?? 0) === 0 ? s.emptyHost : s.noMatch;
  return (
    <div className="snippet-menu" data-corner={corner} role="dialog" aria-label={s.menu} onKeyDown={onKey}>
      <header>
        <span>{data ? s.menuFor(data.hostName) : s.title}</span>
      </header>
      {open ? (
        detail(open)
      ) : (
        <>
          <input
            className="field"
            type="search"
            autoFocus
            placeholder={s.search}
            aria-label={s.search}
            aria-controls="snippet-menu-list"
            aria-activedescendant={active && `snippet-option-${active.id}`}
            spellCheck={false}
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setCursor(0);
            }}
            onKeyDown={onListKey}
          />
          <div ref={list} id="snippet-menu-list" className="snippet-options" role="listbox" aria-label={s.list}>
            {sections.map(({ key, label, items }) => (
              <div key={key} role="group" aria-label={label}>
                <h3>{label}</h3>
                {items.map((snippet) => {
                  const lines = lineCount(snippet.command);
                  return (
                    <div
                      key={snippet.id}
                      id={`snippet-option-${snippet.id}`}
                      role="option"
                      aria-selected={snippet === active}
                      onMouseMove={() => setCursor(order.indexOf(snippet))}
                      onClick={() => choose(snippet, "paste")}
                    >
                      <span className="snippet-title">
                        {snippet.title}
                        {snippet.danger && <span data-tone="danger">{s.dangerTag}</span>}
                        {lines > 1 && <span>{s.linesTag(lines)}</span>}
                        {snippet.enter && <span>{s.runTag}</span>}
                      </span>
                      <code>{snippet.command.split("\n")[0]}</code>
                    </div>
                  );
                })}
              </div>
            ))}
            {data && order.length === 0 && <p className="muted">{empty}</p>}
            {problem && <p role="alert">{problem}</p>}
          </div>
          <footer>
            <span className="muted">{s.menuHint}</span>
            <button type="button" className="plain manage" onClick={onManage}>
              <Icon name="settings" />
              {s.manage}
              {manageKey && <span className="muted">{manageKey}</span>}
            </button>
          </footer>
        </>
      )}
      {confirm && (
        <ConfirmDialog
          title={confirm.action === "paste" ? s.confirmTitle : s.confirmCopyTitle}
          body={[
            confirm.detail.danger &&
              (confirm.detail.danger.kind === "pattern"
                ? s.dangerPattern(confirm.detail.danger.pattern)
                : s.dangerMarked),
            confirm.detail.runsEarly && s.runsEarly(lineCount(confirm.detail.command) - 1),
            confirm.detail.guarded && s.guarded(data?.hostName ?? ""),
          ]
            .filter(Boolean)
            .join(" ")}
          detail={confirm.detail.command}
          accept={confirm.action === "paste" ? s.confirmPaste : s.confirmCopy}
          onAnswer={(accepted) => {
            const { action, open: target } = confirm;
            setConfirm(null);
            if (accepted) {
              use(action, target, true);
            }
          }}
        />
      )}
    </div>
  );
}
