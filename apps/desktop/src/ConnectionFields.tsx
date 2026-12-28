import { isFtp, PROTOCOLS, portFor } from "./hosts";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import type { Host, HostInput, UserProfile } from "./ipc";

interface Props {
  value: HostInput;
  /** Teks isian port, supaya isian yang belum selesai diketik tidak langsung berubah jadi angka. */
  port: string;
  onChange: (change: Partial<HostInput>) => void;
  onPort: (port: string) => void;
  /** Host SSH yang boleh jadi jump host. */
  jumpHosts: readonly Host[];
  users: readonly UserProfile[];
  onManageUsers: () => void;
  autoFocus?: boolean;
}

type TextField = "host" | "username" | "privateKeyPath";

/** Alamat, login, protokol, jump host, dan cara login. Dipakai form host dan Quick connect. */
export function ConnectionFields({ value, port, onChange, onPort, jumpHosts, users, onManageUsers, autoFocus = false }: Props) {
  const t = useMessages();
  const ftp = isFtp(value);
  const user = users.find(({ id }) => id === value.userId);
  const text = (name: TextField, label: string, hint?: string) => (
    <label className="wide">
      {label}
      <input
        className="field"
        name={name}
        value={value[name] ?? ""}
        required
        placeholder={hint}
        autoFocus={autoFocus && name === "host"}
        spellCheck={false}
        autoComplete="off"
        onChange={(event) => onChange({ [name]: event.target.value })}
      />
    </label>
  );

  return (
    <>
      <div className="wide host-port">
        {text("host", t.form.host)}
        <label>
          {t.form.port}
          <input
            className="field"
            name="port"
            type="number"
            min={1}
            max={65535}
            required
            value={port}
            onChange={(event) => onPort(event.target.value)}
          />
        </label>
      </div>
      <div className="wide user-pick">
        <label>
          {t.users.profile}
          <select
            className="field"
            name="userId"
            value={user?.id ?? ""}
            onChange={(event) => onChange({ userId: event.target.value || null })}
          >
            <option value="">{t.users.none}</option>
            {users.map(({ id, name, username }) => (
              <option key={id} value={id}>
                {name} ({username})
              </option>
            ))}
          </select>
        </label>
        <button type="button" className="button" data-tip={t.users.manageTip} onClick={onManageUsers}>
          <Icon name="user" />
          {t.users.manage}
        </button>
      </div>
      {user ? <p className="wide muted">{t.users.hint(ftp)}</p> : text("username", t.form.username)}
      <label className="wide">
        {t.form.protocol}
        <select
          className="field"
          name="protocol"
          value={value.protocol}
          onChange={(event) => {
            const protocol = event.target.value as Host["protocol"];
            onPort(String(portFor(Number(port), value.protocol, protocol)));
            onChange({ protocol });
          }}
        >
          {PROTOCOLS.map((protocol) => (
            <option key={protocol} value={protocol}>
              {t.form.protocols[protocol]}
            </option>
          ))}
        </select>
      </label>
      {value.protocol === "FTP" && (
        <p className="wide form-warning" role="note">
          {t.form.plainFtp}
        </p>
      )}
      {!ftp && (
        <>
          <label className="wide">
            {t.form.jump}
            <select
              className="field"
              name="jumpHostId"
              value={value.jumpHostId ?? ""}
              onChange={(event) => onChange({ jumpHostId: event.target.value || null })}
            >
              <option value="">{t.form.noJump}</option>
              {jumpHosts.map(({ id, name }) => (
                <option key={id} value={id}>
                  {name}
                </option>
              ))}
            </select>
          </label>
          <label className="wide">
            {t.form.auth}
            <select
              className="field"
              name="authMethod"
              value={value.authMethod}
              onChange={(event) => onChange({ authMethod: event.target.value as Host["authMethod"] })}
            >
              {(["AGENT", "KEY", "PASSWORD"] as const).map((method) => (
                <option key={method} value={method}>
                  {t.form.authMethods[method]}
                </option>
              ))}
            </select>
          </label>
          {value.authMethod === "KEY" && text("privateKeyPath", t.form.keyPath, "~/.ssh/id_ed25519")}
        </>
      )}
    </>
  );
}
