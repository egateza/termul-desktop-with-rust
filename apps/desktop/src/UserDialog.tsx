import { useCallback, useEffect, useRef, useState } from "react";
import { ConfirmDialog } from "./ConfirmDialog";
import { closeOnEscape } from "./dialogs";
import { HostSecrets } from "./HostSecrets";
import { USER_SECRETS } from "./hosts";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import type { Host, SaveResult, UserProfile } from "./ipc";

interface Props {
  users: readonly UserProfile[];
  /** Semua host, untuk menghitung pemakai tiap profil user. */
  hosts: readonly Host[];
  onSave: (user: UserProfile) => Promise<SaveResult>;
  onDelete: (id: string) => Promise<unknown>;
  onClose: () => void;
}

/** Username dan password yang dipakai bersama oleh beberapa host (ADR 0023). Password-nya diketik di dialog native. */
export function UserDialog({ users, hosts, onSave, onDelete, onClose }: Props) {
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const [editing, setEditing] = useState<UserProfile | null>(null);
  const [deleting, setDeleting] = useState<UserProfile | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => dialog.current?.showModal(), []);

  const fail = useCallback((reason: unknown) => setError(String(reason)), []);
  const edit = (user: UserProfile | null) => {
    setError(null);
    setEditing(user);
  };
  const isNew = !!editing && !users.some(({ id }) => id === editing.id);
  const usedBy = (user: UserProfile) => hosts.filter(({ userId }) => userId === user.id).length;

  const save = async (user: UserProfile) => {
    setBusy(true);
    setError(null);
    try {
      const { secretsProblem } = await onSave(user);
      if (secretsProblem) {
        // Form tetap terbuka, supaya password-nya bisa langsung diisi lagi.
        setError(secretsProblem);
      } else {
        setEditing(null);
      }
    } catch (reason) {
      fail(reason);
    } finally {
      setBusy(false);
    }
  };

  const field = (user: UserProfile, name: "name" | "username", label: string, hint?: string) => (
    <label className="wide">
      {label}
      <input
        className="field"
        name={name}
        value={user[name]}
        placeholder={hint}
        required
        autoFocus={name === "name"}
        spellCheck={false}
        autoComplete="off"
        onChange={({ target }) => setEditing({ ...user, [name]: target.value })}
      />
    </label>
  );

  return (
    <>
      <dialog
        ref={dialog}
        className="modal groups"
        {...closeOnEscape(() => (editing ? edit(null) : dialog.current?.close()))}
        onClose={onClose}
      >
        <h1>{editing ? (isNew ? t.users.newTitle : t.users.editTitle) : t.users.title}</h1>
        {editing ? (
          <form
            className="user-form"
            onSubmit={(event) => {
              event.preventDefault();
              if (!busy) {
                void save(editing);
              }
            }}
          >
            <div className="form-grid">
              {field(editing, "name", t.form.name, t.users.nameHint)}
              {field(editing, "username", t.form.username)}
              <HostSecrets
                id={isNew ? undefined : editing.id}
                draft={editing.id}
                kinds={USER_SECRETS}
                onError={fail}
              />
            </div>
            {error && <p role="alert">{error}</p>}
            <div className="form-actions">
              <button type="button" className="button cancel" disabled={busy} onClick={() => edit(null)}>
                {t.common.cancel}
              </button>
              <button type="submit" className="button primary" disabled={busy}>
                {t.common.save}
              </button>
            </div>
          </form>
        ) : (
          <>
            <p className="muted">{t.users.subtitle}</p>
            <ul>
              {users.map((user) => (
                <li key={user.id}>
                  <Icon name="user" />
                  <span className="group-name">
                    {user.name} <span className="muted">{user.username}</span>
                  </span>
                  <span className="muted">{t.groups.hosts(usedBy(user))}</span>
                  <button
                    type="button"
                    className="button"
                    aria-label={`${t.common.edit} ${user.name}`}
                    onClick={() => edit(user)}
                  >
                    <Icon name="edit" />
                    {t.common.edit}
                  </button>
                  <button
                    type="button"
                    className="button remove"
                    aria-label={`${t.common.delete} ${user.name}`}
                    onClick={() => setDeleting(user)}
                  >
                    <Icon name="delete" />
                    {t.common.delete}
                  </button>
                </li>
              ))}
              {users.length === 0 && <li className="muted">{t.users.empty}</li>}
            </ul>
            {error && <p role="alert">{error}</p>}
            <div className="form-actions">
              <button
                type="button"
                className="button"
                onClick={() => edit({ id: crypto.randomUUID(), name: "", username: "" })}
              >
                <Icon name="add" />
                {t.common.add}
              </button>
              <button type="button" className="button primary cancel" onClick={() => dialog.current?.close()}>
                {t.common.done}
              </button>
            </div>
          </>
        )}
      </dialog>
      {deleting && (
        <ConfirmDialog
          title={t.users.deleteTitle(deleting.name)}
          body={t.users.deleteBody(usedBy(deleting))}
          accept={t.common.delete}
          onAnswer={(accepted) => {
            setDeleting(null);
            if (accepted) {
              setError(null);
              onDelete(deleting.id).catch(fail);
            }
          }}
        />
      )}
    </>
  );
}
