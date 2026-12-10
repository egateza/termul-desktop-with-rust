import { useEffect, useRef, useState } from "react";
import { closeOnEscape } from "./dialogs";
import { printable } from "./files";
import { useMessages } from "./i18n";

interface Props {
  title: string;
  label: string;
  accept: string;
  initial?: string;
  /** Jumlah karakter awal yang langsung terpilih, misalnya nama tanpa ekstensinya. Tanpa ini, semuanya. */
  selected?: number;
  valid: (value: string) => boolean;
  /** Keterangan di bawah isian. */
  hint?: (value: string) => string;
  /** Dialog tetap terbuka dengan pesannya kalau gagal. */
  onSubmit: (value: string) => Promise<unknown>;
  onClose: () => void;
}

/** Dialog satu isian: folder baru, ganti nama, dan ubah izin di panel file, juga ganti nama grup host. */
export function FileFieldDialog(props: Props) {
  const { title, label, accept, initial = "", selected, valid, hint, onSubmit, onClose } = props;
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const [value, setValue] = useState(initial);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const selectTo = useRef(selected ?? initial.length);

  useEffect(() => {
    dialog.current?.showModal();
    field.current?.focus();
    field.current?.setSelectionRange(0, selectTo.current);
  }, []);

  const escape = closeOnEscape(() => dialog.current?.close());
  return (
    <dialog
      ref={dialog}
      className="modal file-field"
      aria-label={title}
      tabIndex={escape.tabIndex}
      onKeyDown={(event) => {
        // Panel file di bawahnya punya shortcut sendiri.
        event.stopPropagation();
        escape.onKeyDown(event);
      }}
      onClose={onClose}
    >
      <h1>{title}</h1>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (busy || !valid(value)) {
            return;
          }
          setBusy(true);
          setError(null);
          onSubmit(value).then(
            () => dialog.current?.close(),
            (reason: unknown) => {
              setError(printable(String(reason)));
              setBusy(false);
              field.current?.focus();
            },
          );
        }}
      >
        <label>
          {label}
          <input
            ref={field}
            className="field"
            spellCheck={false}
            autoComplete="off"
            value={value}
            onChange={(event) => setValue(event.target.value)}
          />
        </label>
        {hint && <p className="muted">{hint(value)}</p>}
        {error && <p role="alert">{error}</p>}
        <div className="form-actions">
          <button type="submit" className="button primary" disabled={busy || !valid(value)}>
            {accept}
          </button>
          <button type="button" className="button cancel" onClick={() => dialog.current?.close()}>
            {t.common.cancel}
          </button>
        </div>
      </form>
    </dialog>
  );
}
