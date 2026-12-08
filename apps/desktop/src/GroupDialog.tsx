import { useEffect, useRef, useState } from "react";
import { ConfirmDialog } from "./ConfirmDialog";
import { closeOnEscape } from "./dialogs";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import type { HostChange, HostGroup } from "./ipc";

interface Props {
  groups: HostGroup[];
  onChange: (change: HostChange) => Promise<unknown>;
  onRenamed: (from: string, to: string) => void;
  onClose: () => void;
}

function parent(group: string): string {
  return group.slice(0, Math.max(group.lastIndexOf("/"), 0));
}

function label(group: string): string {
  return group.slice(group.lastIndexOf("/") + 1);
}

export function GroupDialog({ groups, onChange, onRenamed, onClose }: Props) {
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const [added, setAdded] = useState("");
  const [renaming, setRenaming] = useState<{ group: string; name: string } | null>(null);
  const [deleting, setDeleting] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => dialog.current?.showModal(), []);

  const named = groups.filter(({ name }) => name);
  const hostsWithin = (group: string) =>
    named
      .filter(({ name }) => name === group || name.startsWith(`${group}/`))
      .reduce((sum, { hosts }) => sum + hosts.length, 0);
  const run = (change: HostChange, done?: () => void) => {
    setError(null);
    onChange(change).then(done, (reason: unknown) => setError(String(reason)));
  };

  const renameForm = (group: string, name: string) => (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        const trimmed = name.trim();
        run({ kind: "renameGroup", group, name: trimmed }, () => {
          setRenaming(null);
          onRenamed(group, parent(group) ? `${parent(group)}/${trimmed}` : trimmed);
        });
      }}
    >
      <input
        className="field"
        aria-label={t.groups.name}
        autoFocus
        required
        spellCheck={false}
        value={name}
        onChange={({ target }) => setRenaming({ group, name: target.value })}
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

  const row = (group: string, hosts: number) => {
    const siblings = named.filter(({ name }) => parent(name) === parent(group));
    const index = siblings.findIndex(({ name }) => name === group);
    return (
      <>
        <span className="group-name">{label(group)}</span>
        <span className="muted">{t.groups.hosts(hosts)}</span>
        <button
          type="button"
          className="plain up"
          aria-label={t.manager.moveUp(group)}
          disabled={index === 0}
          onClick={() => run({ kind: "shiftGroup", group, up: true })}
        >
          <Icon name="chevron-down" className="flip" />
        </button>
        <button
          type="button"
          className="plain down"
          aria-label={t.manager.moveDown(group)}
          disabled={index === siblings.length - 1}
          onClick={() => run({ kind: "shiftGroup", group, up: false })}
        >
          <Icon name="chevron-down" />
        </button>
        <button
          type="button"
          className="button rename"
          aria-label={t.groups.rename(group)}
          onClick={() => {
            setError(null);
            setRenaming({ group, name: label(group) });
          }}
        >
          <Icon name="edit" />
          {t.groups.renameShort}
        </button>
        <button
          type="button"
          className="button remove"
          aria-label={t.groups.remove(group)}
          onClick={() => setDeleting(group)}
        >
          <Icon name="delete" />
          {t.common.delete}
        </button>
      </>
    );
  };

  return (
    <>
      <dialog
        ref={dialog}
        className="modal groups"
        {...closeOnEscape(() => dialog.current?.close())}
        onClose={onClose}
      >
        <h1>{t.groups.title}</h1>
        <p className="muted">{t.groups.subtitle}</p>
        <ul>
          {named.map(({ name, hosts }) => (
            <li
              key={name}
              data-group={name}
              style={{ paddingLeft: (name.split("/").length - 1) * 18 }}
            >
              {renaming?.group === name
                ? renameForm(name, renaming.name)
                : row(name, hosts.length)}
            </li>
          ))}
          {named.length === 0 && <li className="muted">{t.groups.empty}</li>}
        </ul>
        {error && <p role="alert">{error}</p>}
        <form
          className="new-group"
          onSubmit={(event) => {
            event.preventDefault();
            run({ kind: "addGroup", group: added }, () => setAdded(""));
          }}
        >
          <input
            className="field"
            aria-label={t.groups.newGroup}
            placeholder={`${t.groups.newGroup}, ${t.form.groupHint}`}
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
          title={t.groups.remove(label(deleting))}
          body={t.groups.confirmDelete(deleting, hostsWithin(deleting))}
          accept={t.common.delete}
          onAnswer={(accepted) => {
            setDeleting(null);
            if (accepted) {
              run({ kind: "deleteGroup", group: deleting });
            }
          }}
        />
      )}
    </>
  );
}
