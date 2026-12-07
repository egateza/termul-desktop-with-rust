import { useState } from "react";
import type { SshAuth, SshTarget } from "./ipc";

interface Server {
  host: string;
  port: string;
  username: string;
  auth: SshAuth["kind"];
  keyPath: string;
}

const EMPTY: Server = { host: "", port: "22", username: "", auth: "password", keyPath: "" };

const AUTH_LABELS: Record<SshAuth["kind"], string> = {
  password: "Password",
  key: "Private key",
  defaultKeys: "Key di ~/.ssh, lalu password",
};

function toTarget(server: Server, jump: SshTarget | null): SshTarget {
  const { auth: kind } = server;
  return {
    host: server.host.trim(),
    port: Number(server.port),
    username: server.username.trim(),
    auth: kind === "key" ? { kind, path: server.keyPath.trim() } : { kind },
    jump,
  };
}

/** Form uji Fase 0, diganti profil host di M3. Tidak ada kolom password: Rust memintanya lewat dialog native. */
export function SshForm({ onConnect }: { onConnect: (target: SshTarget) => void }) {
  const [server, setServer] = useState(EMPTY);
  const [jump, setJump] = useState(EMPTY);
  const [useJump, setUseJump] = useState(false);

  return (
    <form
      className="ssh-form"
      onSubmit={(event) => {
        event.preventDefault();
        onConnect(toTarget(server, useJump ? toTarget(jump, null) : null));
      }}
    >
      <ServerFields prefix="Server" value={server} onChange={setServer} />
      {useJump && <ServerFields prefix="Jump host" value={jump} onChange={setJump} />}
      <div>
        <button type="submit" className="button primary">
          Sambungkan
        </button>
        <label className="check">
          <input
            type="checkbox"
            checked={useJump}
            onChange={(event) => setUseJump(event.target.checked)}
          />{" "}
          Lewat jump host
        </label>
      </div>
    </form>
  );
}

function ServerFields({
  prefix,
  value,
  onChange,
}: {
  prefix: string;
  value: Server;
  onChange: (server: Server) => void;
}) {
  const text = (name: "host" | "username" | "keyPath", label: string) => (
    <label>
      {label}
      <input
        className="field"
        name={name}
        value={value[name]}
        required
        spellCheck={false}
        autoComplete="off"
        onChange={(event) => onChange({ ...value, [name]: event.target.value })}
      />
    </label>
  );
  return (
    <div>
      {text("host", prefix)}
      <label>
        Port
        <input
          className="field"
          name="port"
          type="number"
          min={1}
          max={65535}
          required
          value={value.port}
          onChange={(event) => onChange({ ...value, port: event.target.value })}
        />
      </label>
      {text("username", "Username")}
      <label>
        Login
        <select
          className="field"
          name="auth"
          value={value.auth}
          onChange={(event) => onChange({ ...value, auth: event.target.value as SshAuth["kind"] })}
        >
          {Object.entries(AUTH_LABELS).map(([kind, label]) => (
            <option key={kind} value={kind}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {value.auth === "key" && text("keyPath", "Lokasi file key")}
    </div>
  );
}
