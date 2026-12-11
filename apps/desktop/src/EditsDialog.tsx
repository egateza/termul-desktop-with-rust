import { useEffect, useMemo, useRef, useState } from "react";
import { closeOnEscape } from "./dialogs";
import { baseName, printable } from "./files";
import { useMessages } from "./i18n";
import { Icon, type IconName } from "./icons";
import { actOnEdit, type EditAction, type EditRow } from "./ipc";

interface Props {
  edits: EditRow[];
  onError: (reason: unknown) => void;
  onClose: () => void;
}

/** File server yang sedang diedit di aplikasi lokal. Daftarnya dikirim Rust setiap kali berubah. */
export function EditsDialog({ edits, onError, onClose }: Props) {
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const [busy, setBusy] = useState<number | null>(null);
  const dates = useMemo(() => new Intl.DateTimeFormat(t.locale, { timeStyle: "short" }), [t]);

  useEffect(() => {
    dialog.current?.showModal();
  }, []);

  const act = (edit: number, action: EditAction) => {
    setBusy(edit);
    actOnEdit(edit, action)
      .catch(onError)
      .finally(() => setBusy(null));
  };
  const actions: [EditAction, IconName, string, string?][] = [
    ["reopen", "edit", t.edits.reopen],
    ["upload", "upload", t.edits.upload],
    ["viewServer", "show", t.edits.viewServer],
    ["openFolder", "folder-open", t.edits.openFolder],
    ["finish", "check", t.edits.finish, t.edits.finishTip],
  ];

  const escape = closeOnEscape(() => dialog.current?.close());
  return (
    <dialog
      ref={dialog}
      className="modal edits"
      aria-label={t.edits.title}
      tabIndex={escape.tabIndex}
      onKeyDown={escape.onKeyDown}
      onClose={onClose}
    >
      <h1>{t.edits.title}</h1>
      <p className="muted">{t.edits.intro}</p>
      <ul className="edit-list">
        {edits.map(({ id, address, path, status, message, uploaded, root }) => (
          <li key={id} data-status={status}>
            <Icon name={status === "failed" ? "warning" : status === "uploading" ? "loading" : "file-text"} />
            <div className="edit-name">
              <strong data-tip={printable(path)}>
                {printable(baseName(path))}
                {root && <span className="edit-root">{t.edits.root}</span>}
              </strong>
              <span className="muted">
                {printable(address)}:{printable(path)}
              </span>
              <span>
                {t.edits.status[status]}
                {uploaded !== null && ` · ${t.edits.uploadedAt(dates.format(uploaded))}`}
              </span>
              {message && <span role="alert">{printable(message)}</span>}
            </div>
            <div className="edit-actions">
              {actions
                .filter(([action]) => action !== "upload" || status === "failed")
                .map(([action, icon, label, tip]) => (
                  <button
                    key={action}
                    type="button"
                    className="plain"
                    aria-label={label}
                    data-tip={tip ?? label}
                    disabled={busy === id}
                    onClick={() => act(id, action)}
                  >
                    <Icon name={icon} />
                  </button>
                ))}
            </div>
          </li>
        ))}
        {edits.length === 0 && <li className="empty muted">{t.edits.empty}</li>}
      </ul>
      <div className="form-actions">
        <button type="button" className="button cancel" onClick={() => dialog.current?.close()}>
          {t.common.close}
        </button>
      </div>
    </dialog>
  );
}
