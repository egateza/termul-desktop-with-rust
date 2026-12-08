import { useEffect, useRef, useState } from "react";
import type { Host, HostGroup, HostInput } from "./ipc";

interface Props {
  /** `null` berarti host baru. */
  host: Host | null;
  groups: HostGroup[];
  onSave: (host: HostInput) => Promise<void>;
  onDelete: (host: Host) => Promise<void>;
  onClose: () => void;
}

const EMPTY: HostInput = {
  name: "",
  group: "",
  host: "",
  port: 22,
  username: "",
  authMethod: "AGENT",
  privateKeyPath: null,
  jumpHostId: null,
  environment: "NONE",
  initialDirectory: null,
  notes: null,
  sensitive: null,
};

type TextField = "name" | "group" | "host" | "username" | "privateKeyPath" | "initialDirectory";

/** Tidak ada kolom password: Rust memintanya lewat dialog native saat menyambung. */
export function HostForm({ host, groups, onSave, onDelete, onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [value, setValue] = useState<HostInput>(host ?? EMPTY);
  const [port, setPort] = useState(String(value.port));
  const [error, setError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);

  useEffect(() => dialog.current?.showModal(), []);

  const set = (change: Partial<HostInput>) => setValue((current) => ({ ...current, ...change }));
  const run = (action: Promise<void>) => {
    setError(null);
    action.then(onClose, (reason: unknown) => setError(String(reason)));
  };
  const text = (name: TextField, label: string, required = false, hint?: string) => (
    <label>
      {label}
      <input
        className="field"
        name={name}
        value={value[name] ?? ""}
        required={required}
        placeholder={hint}
        spellCheck={false}
        autoComplete="off"
        list={name === "group" ? "host-groups" : undefined}
        onChange={(event) => set({ [name]: event.target.value })}
      />
    </label>
  );

  return (
    <dialog ref={dialog} className="host-form" onClose={onClose}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          run(onSave({ ...value, port: Number(port) }));
        }}
      >
        <h1>{host ? "Edit host" : "Host baru"}</h1>
        <div className="form-grid">
          {text("name", "Nama", true)}
          {text("group", "Grup", false, "mis. Produksi/Backend")}
          <datalist id="host-groups">
            {groups.map(({ name }) => name && <option key={name} value={name} />)}
          </datalist>
          {text("host", "Alamat host", true)}
          <label>
            Port
            <input
              className="field"
              name="port"
              type="number"
              min={1}
              max={65535}
              required
              value={port}
              onChange={(event) => setPort(event.target.value)}
            />
          </label>
          {text("username", "Username", true)}
          <label>
            Login
            <select
              className="field"
              name="authMethod"
              value={value.authMethod}
              onChange={(event) => set({ authMethod: event.target.value as Host["authMethod"] })}
            >
              <option value="AGENT">Key di ~/.ssh, lalu password</option>
              <option value="KEY">File private key</option>
              <option value="PASSWORD">Password</option>
            </select>
          </label>
          {value.authMethod === "KEY" &&
            text("privateKeyPath", "Lokasi private key", true, "~/.ssh/id_ed25519")}
          <label>
            Jump host
            <select
              className="field"
              name="jumpHostId"
              value={value.jumpHostId ?? ""}
              onChange={(event) => set({ jumpHostId: event.target.value || null })}
            >
              <option value="">Tanpa jump host</option>
              {groups
                .flatMap(({ hosts }) => hosts)
                .filter(({ id }) => id !== host?.id)
                .map(({ id, name }) => (
                  <option key={id} value={id}>
                    {name}
                  </option>
                ))}
            </select>
          </label>
          <label>
            Environment
            <select
              className="field"
              name="environment"
              value={value.environment}
              onChange={(event) => set({ environment: event.target.value as Host["environment"] })}
            >
              <option value="NONE">Tidak ditentukan</option>
              <option value="DEV">Development</option>
              <option value="STAGING">Staging</option>
              <option value="PROD">Produksi</option>
            </select>
          </label>
          <label>
            Host sensitif
            <select
              className="field"
              name="sensitive"
              value={String(value.sensitive)}
              onChange={({ target }) =>
                set({ sensitive: target.value === "null" ? null : target.value === "true" })
              }
            >
              <option value="null">Ya kalau produksi</option>
              <option value="true">Ya</option>
              <option value="false">Tidak</option>
            </select>
          </label>
          {text("initialDirectory", "Folder awal")}
          <label className="wide">
            Catatan (jangan isi password)
            <textarea
              className="field"
              name="notes"
              rows={2}
              value={value.notes ?? ""}
              onChange={(event) => set({ notes: event.target.value })}
            />
          </label>
        </div>
        {error && <p role="alert">{error}</p>}
        <div className="form-actions">
          {host && (
            <button
              type="button"
              className="button danger"
              onClick={() => (confirming ? run(onDelete(host)) : setConfirming(true))}
            >
              {confirming ? "Yakin hapus?" : "Hapus"}
            </button>
          )}
          <button type="button" className="button cancel" onClick={onClose}>
            Batal
          </button>
          <button type="submit" className="button primary">
            Simpan
          </button>
        </div>
      </form>
    </dialog>
  );
}
