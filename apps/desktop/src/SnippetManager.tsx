import { type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";
import { ConfirmDialog } from "./ConfirmDialog";
import { closeOnEscape } from "./dialogs";
import { ExportDialog } from "./ExportDialog";
import { useMessages } from "./i18n";
import { Icon, type IconName } from "./icons";
import { ImportButton } from "./ImportButton";
import {
  changeSnippets,
  exportSnippets,
  type HostGroup,
  importJavaSnippets,
  importSnippetFile,
  listSnippets,
  saveSnippet,
  type Snippet,
  type SnippetChange,
  type SnippetInput,
  type SnippetList,
  snippetExportPreview,
  snippetJavaFound,
} from "./ipc";
import { NameListDialog } from "./NameListDialog";
import { useShortcut } from "./ShortcutsContext";
import { SnippetForm } from "./SnippetForm";
import { lineCount, matchesSnippet } from "./snippets";

type View = { kind: "all" } | { kind: "favorites" } | { kind: "category"; id: string };

interface Props {
  /** Grup dan host untuk pilihan cakupan. */
  groups: HostGroup[];
  onNotify: (text: string) => void;
  onClose: () => void;
}

/** Snippet yang sedang diedit di panel kanan. `isNew` = belum pernah disimpan. */
interface Editing {
  key: number;
  snippet: SnippetInput;
  isNew: boolean;
}

function inView(snippet: Snippet, view: View, known: Set<string>): boolean {
  switch (view.kind) {
    case "all":
      return true;
    case "favorites":
      return snippet.favorite;
    case "category":
      return view.id ? snippet.category === view.id : !known.has(snippet.category);
  }
}

function blank(view: View): SnippetInput {
  return {
    id: crypto.randomUUID(),
    title: "",
    command: "",
    enter: false,
    category: view.kind === "category" ? view.id : "",
    favorite: view.kind === "favorites",
    dangerous: false,
    scope: { kind: "all" },
    variables: {},
  };
}

/** Kelola snippet, seperti Snippet manager versi Java. Isi dan urutannya disimpan Rust di `snippets.json`. */
export function SnippetManager({ groups, onNotify, onClose }: Props) {
  const t = useMessages();
  const s = t.snippets;
  const dialog = useRef<HTMLDialogElement>(null);
  const rows = useRef<HTMLDivElement>(null);
  const searchField = useRef<HTMLInputElement>(null);
  const shortcut = useShortcut("openSnippets");
  const [list, setList] = useState<SnippetList | null>(null);
  const [view, setView] = useState<View>({ kind: "all" });
  const [query, setQuery] = useState("");
  const [editing, setEditing] = useState<Editing | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [discarding, setDiscarding] = useState<(() => void) | null>(null);
  const [deleting, setDeleting] = useState<Snippet | null>(null);
  const [exporting, setExporting] = useState(false);
  const [extras, setExtras] = useState(true);
  const [allCategories, setAllCategories] = useState(false);
  const [managingCategories, setManagingCategories] = useState(false);
  const touched = useRef(false);
  const nextKey = useRef(0);

  const fail = useCallback((reason: unknown) => setError(String(reason)), []);

  useEffect(() => {
    dialog.current?.showModal();
    listSnippets().then(setList, fail);
  }, [fail]);

  const all = list?.snippets ?? [];
  const categories = list?.categories ?? [];
  const known = new Set(categories.map(({ id }) => id));
  const shown = all.filter((snippet) => inView(snippet, view, known) && matchesSnippet(snippet, query));
  const current = editing && !editing.isNew ? all.find(({ id }) => id === editing.snippet.id) : undefined;

  /** Menjalankan `action` setelah user setuju membuang isian form yang belum disimpan. */
  const leave = (action: () => void) => {
    if (editing && touched.current) {
      setDiscarding(() => action);
    } else {
      action();
    }
  };
  const edit = (snippet: SnippetInput | null, isNew = false) => {
    touched.current = false;
    nextKey.current += 1;
    setError(null);
    setEditing(snippet && { key: nextKey.current, snippet, isNew });
  };
  const change = (next: SnippetChange, done?: string) =>
    changeSnippets(next).then((saved) => {
      setList(saved);
      if (done) {
        onNotify(done);
      }
    }, fail);

  const save = (snippet: SnippetInput) => {
    setSaving(true);
    setError(null);
    saveSnippet(snippet)
      .then((saved) => {
        setList(saved);
        const stored = saved.snippets.find(({ id }) => id === snippet.id);
        edit(stored ?? null);
        onNotify(s.saved(stored?.title ?? snippet.title));
      }, fail)
      .finally(() => setSaving(false));
  };
  const duplicate = (snippet: Snippet) =>
    edit({ ...snippet, id: crypto.randomUUID(), title: s.copyName(snippet.title) }, true);
  const move = (snippet: Snippet, step: -1 | 1) => {
    const neighbor = shown[shown.indexOf(snippet) + step];
    if (neighbor) {
      void change({ kind: "move", id: snippet.id, to: all.indexOf(neighbor) });
    }
  };

  const onListKey = (event: KeyboardEvent) => {
    const index = current ? shown.indexOf(current) : -1;
    const targets: Record<string, number> = {
      ArrowUp: index - 1,
      ArrowDown: index + 1,
      Home: 0,
      End: shown.length - 1,
    };
    const target = targets[event.key];
    if (target !== undefined) {
      event.preventDefault();
      if (event.altKey) {
        if (current && event.key.startsWith("Arrow")) {
          move(current, event.key === "ArrowUp" ? -1 : 1);
        }
        return;
      }
      const next = shown[target];
      if (next) {
        leave(() => edit(next));
      }
    } else if (event.key === "Delete" && current) {
      setDeleting(current);
    }
  };

  // Satu lapis setiap kali: form, lalu dialog ini.
  const escape = closeOnEscape(() => {
    if (editing) {
      leave(() => edit(null));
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
      event.preventDefault();
      searchField.current?.focus();
      searchField.current?.select();
    } else if (key === "n") {
      event.preventDefault();
      leave(() => edit(blank(view), true));
    } else if (key === "e" && all.length > 0) {
      event.preventDefault();
      setExporting(true);
    } else if (key === "d" && current) {
      event.preventDefault();
      leave(() => duplicate(current));
    }
  };

  const navItem = (target: View, icon: IconName, label: string, count: number) => {
    const key = target.kind === "category" ? `category:${target.id}` : target.kind;
    const active =
      target.kind === view.kind && (target.kind !== "category" || (view.kind === "category" && view.id === target.id));
    return (
      <button
        key={key}
        type="button"
        aria-current={active || undefined}
        onClick={() => setView(target)}
      >
        <Icon name={icon} />
        <span>{label}</span>
        <span>{count}</span>
      </button>
    );
  };

  const row = (snippet: Snippet, index: number) => {
    const [firstLine] = snippet.command.split("\n");
    const lines = lineCount(snippet.command);
    return (
      <div
        key={snippet.id}
        id={`snippet-${snippet.id}`}
        className="host-row snippet-row"
        role="option"
        aria-selected={snippet.id === current?.id}
        onClick={() => leave(() => edit(snippet))}
      >
        <span
          className="star"
          data-on={snippet.favorite || undefined}
          data-tip={snippet.favorite ? s.removeFavorite : s.addFavorite}
          onClick={(event) => {
            event.stopPropagation();
            void change({ kind: "favorite", id: snippet.id, favorite: !snippet.favorite });
          }}
        >
          <Icon name="favorite" />
        </span>
        <span className="row-name" data-tip={snippet.title}>
          {snippet.title}
        </span>
        <span className="row-address" data-tip={snippet.command}>
          {firstLine}
        </span>
        <span className="badges">
          {snippet.danger && <span data-tone="danger">{s.dangerTag}</span>}
          {lines > 1 && <span>{s.linesTag(lines)}</span>}
          {snippet.enter && <span>{s.runTag}</span>}
        </span>
        <span className="row-move">
          {([-1, 1] as const).map((step) => (
            <button
              key={step}
              type="button"
              className="plain"
              tabIndex={-1}
              disabled={index + step < 0 || index + step >= shown.length}
              aria-label={step < 0 ? s.moveUp(snippet.title) : s.moveDown(snippet.title)}
              onClick={(event) => {
                event.stopPropagation();
                move(snippet, step);
              }}
            >
              <Icon name="chevron-down" className={step < 0 ? "flip" : undefined} />
            </button>
          ))}
        </span>
      </div>
    );
  };

  const emptyText = all.length === 0 ? s.emptyAll : query.trim() ? s.noMatch : s.emptyView;
  const exportItems = (snippets: Snippet[]) => snippets.map(({ id, title }) => ({ id, name: title }));
  const exportOptions = (ids: string[]) => ({ ids, extras, allCategories });

  return (
    <>
      <dialog
        ref={dialog}
        className="modal manager snippets"
        aria-label={s.manage}
        tabIndex={escape.tabIndex}
        onKeyDown={onKey}
        onClose={onClose}
      >
        <header>
          <h1>{s.manage}</h1>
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
            placeholder={s.searchManager}
            aria-label={s.search}
            spellCheck={false}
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
          <span className="muted">{s.count(shown.length, all.length)}</span>
          <ImportButton
            texts={s.import}
            javaFound={snippetJavaFound}
            onError={fail}
            onImport={(source) => {
              const imported = source === "java" ? importJavaSnippets() : importSnippetFile();
              imported.then((result) => {
                if (result) {
                  setList(result.list);
                  onNotify(s.importResult(result.report));
                }
              }, fail);
            }}
          />
          <button
            type="button"
            className="button export"
            data-tip={s.export.tip}
            disabled={all.length === 0}
            onClick={() => setExporting(true)}
          >
            <Icon name="export" />
            {s.export.button}
          </button>
          <button
            type="button"
            className="button primary new"
            data-tip="Ctrl+N"
            onClick={() => leave(() => edit(blank(view), true))}
          >
            <Icon name="add" />
            {s.newSnippet}
          </button>
        </div>

        <div className="manager-body" data-form={editing ? true : undefined}>
          <nav aria-label={s.views}>
            <div className="nav-items">
              {navItem({ kind: "all" }, "snippet", s.all, all.length)}
              {navItem(
                { kind: "favorites" },
                "favorite",
                s.favorites,
                all.filter(({ favorite }) => favorite).length,
              )}
              <h2>{s.categories}</h2>
              {categories.map(({ id, name }) =>
                navItem(
                  { kind: "category", id },
                  "tag",
                  name,
                  all.filter((snippet) => snippet.category === id).length,
                ),
              )}
              {navItem(
                { kind: "category", id: "" },
                "tag",
                s.uncategorized,
                all.filter((snippet) => !known.has(snippet.category)).length,
              )}
            </div>
            <button type="button" className="manage-groups" onClick={() => setManagingCategories(true)}>
              <Icon name="settings" />
              <span>{s.manageCategories}</span>
            </button>
          </nav>

          <section className="manager-list">
            <div
              ref={rows}
              className="rows"
              role="listbox"
              aria-label={s.list}
              aria-activedescendant={current && `snippet-${current.id}`}
              tabIndex={0}
              onKeyDown={onListKey}
            >
              {shown.map(row)}
              {list && shown.length === 0 && <p className="empty">{emptyText}</p>}
            </div>
          </section>

          {editing ? (
            <SnippetForm
                key={editing.key}
                snippet={editing.snippet}
                isNew={editing.isNew}
                categories={categories}
                groups={groups}
                detected={current?.danger?.kind === "pattern" ? current.danger.pattern : null}
                saving={saving}
                error={error}
                actions={
                  current && (
                    <>
                      <button type="button" className="button" onClick={() => leave(() => duplicate(current))}>
                        <Icon name="copy" />
                        {s.duplicate}
                      </button>
                      <button type="button" className="button remove" onClick={() => setDeleting(current)}>
                        <Icon name="delete" />
                        {t.common.delete}
                      </button>
                    </>
                  )
                }
                onSave={save}
                onTouch={() => {
                  touched.current = true;
                }}
                onCancel={() => leave(() => edit(null))}
              />
          ) : (
            <section className="manager-detail muted">
              {s.nothingSelected}
              {error && <p role="alert">{error}</p>}
            </section>
          )}
        </div>

        <footer>
          <span className="muted">{s.hint}</span>
        </footer>
      </dialog>

      {discarding && (
        <ConfirmDialog
          title={s.discardTitle}
          body={s.discardBody}
          accept={s.discard}
          onAnswer={(accepted) => {
            setDiscarding(null);
            if (accepted) {
              touched.current = false;
              discarding();
            }
          }}
        />
      )}
      {deleting && (
        <ConfirmDialog
          title={s.deleteTitle(deleting.title)}
          body={s.deleteBody}
          accept={t.common.delete}
          onAnswer={(accepted) => {
            setDeleting(null);
            if (accepted) {
              if (editing?.snippet.id === deleting.id) {
                edit(null);
              }
              void change({ kind: "delete", id: deleting.id }, s.deleted(deleting.title));
            }
          }}
        />
      )}
      {exporting && (
        <ExportDialog
          texts={s.export}
          all={exportItems(all)}
          shown={exportItems(shown)}
          picked={exportItems(current ? [current] : [])}
          preview={(ids) => snippetExportPreview(exportOptions(ids))}
          save={(ids) => exportSnippets(exportOptions(ids))}
          optionsKey={`${extras}|${allCategories}`}
          options={
            <div className="export-options">
              <label className="check">
                <input type="checkbox" checked={extras} onChange={(event) => setExtras(event.target.checked)} />
                {s.export.extras}
              </label>
              <label className="check">
                <input
                  type="checkbox"
                  checked={allCategories}
                  onChange={(event) => setAllCategories(event.target.checked)}
                />
                {s.export.allCategories}
              </label>
            </div>
          }
          onNotify={onNotify}
          onError={fail}
          onClose={() => setExporting(false)}
        />
      )}
      {managingCategories && (
        <NameListDialog
          texts={s.categoryDialog}
          items={categories.map(({ id, name }, index) => {
            const count = all.filter((snippet) => snippet.category === id).length;
            return {
              key: id,
              label: name,
              detail: s.categoryDialog.items(count),
              depth: 0,
              canMoveUp: index > 0,
              canMoveDown: index < categories.length - 1,
              deleteBody: s.categoryDialog.confirmDelete(name, count),
            };
          })}
          onAdd={(name) => changeSnippets({ kind: "addCategory", name }).then(setList)}
          onRename={(id, name) => changeSnippets({ kind: "renameCategory", id, name }).then(setList)}
          onMove={(id, up) => changeSnippets({ kind: "moveCategory", id, delta: up ? -1 : 1 }).then(setList)}
          onDelete={(id) =>
            changeSnippets({ kind: "deleteCategory", id }).then((saved) => {
              setList(saved);
              if (view.kind === "category" && view.id === id) {
                setView({ kind: "all" });
              }
            })
          }
          onClose={() => setManagingCategories(false)}
        />
      )}
    </>
  );
}
