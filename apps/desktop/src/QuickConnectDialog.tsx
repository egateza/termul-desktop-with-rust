import { useEffect, useRef, useState } from "react";
import { ConnectionFields } from "./ConnectionFields";
import { closeOnEscape } from "./dialogs";
import { printable } from "./files";
import { address, EMPTY_HOST, jumpHostsFrom } from "./hosts";
import { useMessages } from "./i18n";
import { type Host, type HostInput, quickConnect } from "./ipc";

interface Props {
  /** Host tersimpan, untuk pilihan jump host. */
  hosts: readonly Host[];
  onConnect: (host: Host) => void;
  onClose: () => void;
}

/**
 * Menyambung tanpa menyimpan profil. Password ditanyakan Rust lewat dialog native saat menyambung, dan profilnya hilang
 * saat tab terakhirnya ditutup. Host key tetap diingat (ADR 0020).
 */
export function QuickConnectDialog({ hosts, onConnect, onClose }: Props) {
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const [value, setValue] = useState<HostInput>(EMPTY_HOST);
  const [port, setPort] = useState(String(EMPTY_HOST.port));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    dialog.current?.showModal();
  }, []);

  const set = (change: Partial<HostInput>) => setValue((current) => ({ ...current, ...change }));
  const escape = closeOnEscape(() => dialog.current?.close());
  return (
    <dialog
      ref={dialog}
      className="modal quick-connect"
      aria-label={t.quick.title}
      tabIndex={escape.tabIndex}
      onKeyDown={escape.onKeyDown}
      onClose={onClose}
    >
      <h1>{t.quick.title}</h1>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (busy) {
            return;
          }
          const input = { ...value, port: Number(port), initialDirectory: value.initialDirectory || null };
          setBusy(true);
          setError(null);
          quickConnect({ ...input, name: address(input) }).then(
            (host) => {
              setBusy(false);
              if (host) {
                onConnect(host);
                dialog.current?.close();
              }
            },
            (reason: unknown) => {
              setError(printable(String(reason)));
              setBusy(false);
            },
          );
        }}
      >
        <div className="form-grid">
          <ConnectionFields
            value={value}
            port={port}
            onChange={set}
            onPort={setPort}
            jumpHosts={jumpHostsFrom(hosts)}
            autoFocus
          />
          <label className="wide">
            {t.form.directory}
            <input
              className="field"
              name="initialDirectory"
              value={value.initialDirectory ?? ""}
              spellCheck={false}
              autoComplete="off"
              onChange={(event) => set({ initialDirectory: event.target.value })}
            />
          </label>
        </div>
        <p className="muted">{t.quick.note}</p>
        {error && <p role="alert">{error}</p>}
        <div className="form-actions">
          <button type="submit" className="button primary" disabled={busy}>
            {t.quick.connect}
          </button>
          <button type="button" className="button cancel" onClick={() => dialog.current?.close()}>
            {t.common.cancel}
          </button>
        </div>
      </form>
    </dialog>
  );
}
