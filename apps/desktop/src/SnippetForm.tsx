import { type ReactNode, useState } from "react";
import { useMessages } from "./i18n";
import type { HostGroup, SnippetCategory, SnippetInput, SnippetScope } from "./ipc";
import { variableNames } from "./snippets";

interface Props {
  /** Snippet yang diedit, atau snippet baru yang belum disimpan. */
  snippet: SnippetInput;
  isNew: boolean;
  categories: SnippetCategory[];
  /** Untuk pilihan cakupan grup dan host. */
  groups: HostGroup[];
  /** Label pola berbahaya dari Rust untuk perintah yang tersimpan. */
  detected: string | null;
  saving: boolean;
  error: string | null;
  /** Tombol tambahan di kiri bawah, misalnya Duplikat dan Hapus. */
  actions?: ReactNode;
  onSave: (snippet: SnippetInput) => void;
  /** Ada isian yang hilang kalau form ditinggalkan. */
  onTouch: () => void;
  onCancel: () => void;
}

const SCOPES: SnippetScope["kind"][] = ["all", "group", "host"];

/** Panel kanan Kelola snippet. Rust memeriksa ulang semua isinya saat disimpan. */
export function SnippetForm(props: Props) {
  const { categories, groups, saving, onTouch } = props;
  const t = useMessages();
  const s = t.snippets;
  const [value, setValue] = useState(props.snippet);
  // Isi kolom cakupan disimpan terpisah, supaya tidak hilang saat jenis cakupannya diganti-ganti.
  const [group, setGroup] = useState(value.scope.kind === "group" ? value.scope.path : "");
  const [host, setHost] = useState(value.scope.kind === "host" ? value.scope.name : "");

  const set = (change: Partial<SnippetInput>) => {
    onTouch();
    setValue((current) => ({ ...current, ...change }));
  };
  const names = variableNames(value.command);
  const scope = (kind: SnippetScope["kind"]): SnippetScope =>
    kind === "group" ? { kind, path: group } : kind === "host" ? { kind, name: host } : { kind };

  return (
    <section className="manager-detail host-form snippet-form">
      <form
        onSubmit={(event) => {
          event.preventDefault();
          const variables = Object.fromEntries(
            Object.entries(value.variables).filter(([name, text]) => names.includes(name) && text.trim()),
          );
          props.onSave({ ...value, scope: scope(value.scope.kind), variables });
        }}
      >
        <div className="detail-content">
          <h2>{props.isNew ? s.newSnippet : value.title || s.newSnippet}</h2>
          <div className="form-grid">
            <label className="wide">
              {s.titleLabel}
              <input
                className="field"
                name="title"
                required
                maxLength={80}
                autoFocus={props.isNew}
                spellCheck={false}
                autoComplete="off"
                value={value.title}
                onChange={(event) => set({ title: event.target.value })}
              />
            </label>
            <label className="wide">
              {s.command}
              <textarea
                className="field code"
                name="command"
                required
                rows={6}
                maxLength={8000}
                spellCheck={false}
                value={value.command}
                onChange={(event) => set({ command: event.target.value })}
              />
              <small className="muted">{s.commandHint}</small>
            </label>
            <label className="check wide">
              <input
                type="checkbox"
                name="enter"
                checked={value.enter}
                onChange={(event) => set({ enter: event.target.checked })}
              />
              {s.enter}
            </label>
            <label>
              {s.category}
              <select
                className="field"
                name="category"
                value={value.category}
                onChange={(event) => set({ category: event.target.value })}
              >
                <option value="">{s.uncategorized}</option>
                {categories.map(({ id, name }) => (
                  <option key={id} value={id}>
                    {name}
                  </option>
                ))}
              </select>
            </label>
            <label>
              {s.scope}
              <select
                className="field"
                name="scope"
                value={value.scope.kind}
                onChange={(event) => set({ scope: scope(event.target.value as SnippetScope["kind"]) })}
              >
                {SCOPES.map((kind) => (
                  <option key={kind} value={kind}>
                    {s.scopes[kind]}
                  </option>
                ))}
              </select>
            </label>
            {value.scope.kind === "group" && (
              <label className="wide">
                {s.scopeGroup}
                <select
                  className="field"
                  name="scopeGroup"
                  required
                  value={group}
                  onChange={(event) => {
                    onTouch();
                    setGroup(event.target.value);
                  }}
                >
                  <option value="" disabled>
                    {t.manager.chooseGroup}
                  </option>
                  {/* Grup yang sudah tidak ada tetap bisa dipilih, supaya isinya tidak hilang diam-diam. */}
                  {[...new Set([group, ...groups.map(({ name }) => name)])]
                    .filter(Boolean)
                    .map((name) => (
                      <option key={name} value={name}>
                        {name}
                      </option>
                    ))}
                </select>
              </label>
            )}
            {value.scope.kind === "host" && (
              <label className="wide">
                {s.scopeHost}
                <input
                  className="field"
                  name="scopeHost"
                  required
                  spellCheck={false}
                  autoComplete="off"
                  list="snippet-hosts"
                  value={host}
                  onChange={(event) => {
                    onTouch();
                    setHost(event.target.value);
                  }}
                />
                <datalist id="snippet-hosts">
                  {groups.flatMap(({ hosts }) => hosts).map(({ id, name }) => (
                    <option key={id} value={name} />
                  ))}
                </datalist>
              </label>
            )}
            <label className="check wide">
              <input
                type="checkbox"
                name="favorite"
                checked={value.favorite}
                onChange={(event) => set({ favorite: event.target.checked })}
              />
              {s.favorite}
            </label>
            <label className="check wide">
              <input
                type="checkbox"
                name="dangerous"
                checked={value.dangerous}
                onChange={(event) => set({ dangerous: event.target.checked })}
              />
              {s.dangerous}
            </label>
            {props.detected && <p className="wide snippet-danger">{s.detected(props.detected)}</p>}
            {names.length > 0 && (
              <fieldset className="wide snippet-defaults">
                <legend>{s.defaults}</legend>
                <small className="muted">{s.defaultsHint}</small>
                {names.map((name) => (
                  <label key={name}>
                    <code>{name}</code>
                    <input
                      className="field"
                      name={`variable-${name}`}
                      spellCheck={false}
                      autoComplete="off"
                      maxLength={500}
                      value={value.variables[name] ?? ""}
                      onChange={(event) =>
                        set({ variables: { ...value.variables, [name]: event.target.value } })
                      }
                    />
                  </label>
                ))}
              </fieldset>
            )}
          </div>
        </div>
        {/* Di luar bagian yang bisa digulir, supaya selalu terlihat. */}
        {props.error && <p role="alert">{props.error}</p>}
        <div className="detail-actions">
          {props.actions}
          <button type="button" className="button cancel" disabled={saving} onClick={props.onCancel}>
            {t.common.cancel}
          </button>
          <button type="submit" className="button primary" disabled={saving}>
            {t.common.save}
          </button>
        </div>
      </form>
    </section>
  );
}
