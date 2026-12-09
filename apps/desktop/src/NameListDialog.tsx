import { useEffect, useRef, useState } from "react";
import { ConfirmDialog } from "./ConfirmDialog";
import { closeOnEscape } from "./dialogs";
import { useMessages } from "./i18n";
import { Icon } from "./icons";

export interface NameListTexts {
  title: string;
  subtitle: string;
  empty: string;
  /** Label kolom nama. */
  name: string;
  /** Placeholder kolom nama baru. */
  add: string;
  renameShort: string;
  rename: (name: string) => string;
  remove: (name: string) => string;
}

export interface NameListItem {
  key: string;
  label: string;
  /** Misalnya jumlah isinya. */
  detail: string;
  /** Tingkat di pohon; 0 untuk daftar biasa. */
  depth: number;
  canMoveUp: boolean;
  canMoveDown: boolean;
  /** Isi konfirmasi hapus. */
  deleteBody: string;
}

interface Props {
  texts: NameListTexts;
  items: NameListItem[];
  /** Ditampilkan sebagai placeholder kolom nama baru. */
  addHint?: string;
  onAdd: (name: string) => Promise<unknown>;
  onRename: (key: string, name: string) => Promise<unknown>;
  onMove: (key: string, up: boolean) => Promise<unknown>;
  onDelete: (key: string) => Promise<unknown>;
  onClose: () => void;
}

/** Daftar nama yang bisa ditambah, diganti namanya, diurutkan, dan dihapus: grup host dan kategori snippet. */
export function NameListDialog({ texts, items, addHint, onAdd, onRename, onMove, onDelete, onClose }: Props) {
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const [added, setAdded] = useState("");
  const [renaming, setRenaming] = useState<{ key: string; name: string } | null>(null);
  const [deleting, setDeleting] = useState<NameListItem | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => dialog.current?.showModal(), []);

  const run = (change: Promise<unknown>, done?: () => void) => {
    setError(null);
    change.then(done, (reason: unknown) => setError(String(reason)));
  };

  const renameForm = (key: string, name: string) => (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        run(onRename(key, name.trim()), () => setRenaming(null));
      }}
    >
      <input
        className="field"
        aria-label={texts.name}
        autoFocus
        required
        spellCheck={false}
        value={name}
        onChange={({ target }) => setRenaming({ key, name: target.value })}
        onKeyDown={(event) => {
          // Esc pertama hanya membatalkan ganti nama.
          if (event.key === "Escape") {
            event.preventDefault();
            setRenaming(null);
          }
        }}
      />
      <button type="submit" className="button primary">
        {t.common.save}
      </button>
      <button type="button" className="button" onClick={() => setRenaming(null)}>
        {t.common.cancel}
      </button>
    </form>
  );

  const row = (item: NameListItem) => (
    <>
      <span className="group-name">{item.label}</span>
      <span className="muted">{item.detail}</span>
      <button
        type="button"
        className="plain up"
        aria-label={t.manager.moveUp(item.label)}
        disabled={!item.canMoveUp}
        onClick={() => run(onMove(item.key, true))}
      >
        <Icon name="chevron-down" className="flip" />
      </button>
      <button
        type="button"
        className="plain down"
        aria-label={t.manager.moveDown(item.label)}
        disabled={!item.canMoveDown}
        onClick={() => run(onMove(item.key, false))}
      >
        <Icon name="chevron-down" />
      </button>
      <button
        type="button"
        className="button rename"
        aria-label={texts.rename(item.label)}
        onClick={() => {
          setError(null);
          setRenaming({ key: item.key, name: item.label });
        }}
      >
        <Icon name="edit" />
        {texts.renameShort}
      </button>
      <button
        type="button"
        className="button remove"
        aria-label={texts.remove(item.label)}
        onClick={() => setDeleting(item)}
      >
        <Icon name="delete" />
        {t.common.delete}
      </button>
    </>
  );

  return (
    <>
      <dialog
        ref={dialog}
        className="modal groups"
        {...closeOnEscape(() => dialog.current?.close())}
        onClose={onClose}
      >
        <h1>{texts.title}</h1>
        <p className="muted">{texts.subtitle}</p>
        <ul>
          {items.map((item) => (
            <li key={item.key} data-group={item.key} style={{ paddingLeft: item.depth * 18 }}>
              {renaming?.key === item.key ? renameForm(item.key, renaming.name) : row(item)}
            </li>
          ))}
          {items.length === 0 && <li className="muted">{texts.empty}</li>}
        </ul>
        {error && <p role="alert">{error}</p>}
        <form
          className="new-group"
          onSubmit={(event) => {
            event.preventDefault();
            run(onAdd(added), () => setAdded(""));
          }}
        >
          <input
            className="field"
            aria-label={texts.add}
            placeholder={addHint ?? texts.add}
            required
            spellCheck={false}
            value={added}
            onChange={(event) => setAdded(event.target.value)}
          />
          <button type="submit" className="button">
            {t.common.add}
          </button>
        </form>
        <div className="form-actions">
          <button
            type="button"
            className="button primary cancel"
            onClick={() => dialog.current?.close()}
          >
            {t.common.done}
          </button>
        </div>
      </dialog>
      {deleting !== null && (
        <ConfirmDialog
          title={texts.remove(deleting.label)}
          body={deleting.deleteBody}
          accept={t.common.delete}
          onAnswer={(accepted) => {
            setDeleting(null);
            if (accepted) {
              run(onDelete(deleting.key));
            }
          }}
        />
      )}
    </>
  );
}
