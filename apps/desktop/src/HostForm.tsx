import { useCallback, useState } from "react";
import { HostSecrets } from "./HostSecrets";
import { isFtp, PROTOCOLS, portFor } from "./hosts";
import { useMessages } from "./i18n";
import type { Host, HostGroup, HostInput } from "./ipc";

interface Props {
  /** `null` berarti host baru. */
  host: Host | null;
  /** Grup awal untuk host baru. */
  group: string;
  groups: HostGroup[];
  /** `draft` menunjuk password yang diisi sebelum host baru disimpan. */
  onSave: (host: HostInput, draft: string) => Promise<void>;
  saving: boolean;
  /** Ada isian yang hilang kalau form ditinggalkan. */
  onTouch: () => void;
  onCancel: () => void;
}

const EMPTY: HostInput = {
  name: "",
  group: "",
  host: "",
  port: 22,
  username: "",
  protocol: "SSH",
  authMethod: "AGENT",
  privateKeyPath: null,
  jumpHostId: null,
  environment: "NONE",
  initialDirectory: null,
  notes: null,
  sensitive: null,
};

type TextField = "name" | "group" | "host" | "username" | "privateKeyPath" | "initialDirectory";

/** Mengisi panel kanan pengelola host. Tidak ada kolom password: Rust memintanya lewat dialog native, dari tombol di HostSecrets. */
export function HostForm({ host, group, groups, onSave, saving, onTouch, onCancel }: Props) {
  const t = useMessages();
  const [value, setValue] = useState<HostInput>(host ?? { ...EMPTY, group });
  const [port, setPort] = useState(String(value.port));
  const [error, setError] = useState<string | null>(null);
  const [draft] = useState(() => crypto.randomUUID());

  const showError = useCallback((reason: unknown) => setError(String(reason)), []);
  const ftp = isFtp(value);

  const set = (change: Partial<HostInput>) => {
    onTouch();
    setValue((current) => ({ ...current, ...change }));
  };
  const text = (name: TextField, label: string, required = false, hint?: string) => (
    <label className="wide">
      {label}
      <input
        className="field"
        name={name}
        value={value[name] ?? ""}
        required={required}
        placeholder={hint}
        autoFocus={name === "name"}
        spellCheck={false}
        autoComplete="off"
        list={name === "group" ? "host-groups" : undefined}
        onChange={(event) => set({ [name]: event.target.value })}
      />
    </label>
  );

  return (
    <section className="manager-detail host-form">
      <form
        onSubmit={(event) => {
          event.preventDefault();
          // Menyimpan bisa menunggu vault dibuka; submit kedua akan membuat host ganda.
          if (!saving) {
            setError(null);
            onSave({ ...value, port: Number(port) }, draft).catch(showError);
          }
        }}
      >
        <div className="detail-content">
          <h2>{host ? t.form.editTitle : t.form.newTitle}</h2>
          <div className="form-grid">
            {text("name", t.form.name, true)}
            {text("group", t.form.group, false, t.form.groupHint)}
            <datalist id="host-groups">
              {groups.map(({ name }) => name && <option key={name} value={name} />)}
            </datalist>
            <div className="wide host-port">
              {text("host", t.form.host, true)}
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
                  onChange={(event) => {
                    onTouch();
                    setPort(event.target.value);
                  }}
                />
              </label>
            </div>
            {text("username", t.form.username, true)}
            <label className="wide">
              {t.form.protocol}
              <select
                className="field"
                name="protocol"
                value={value.protocol}
                onChange={(event) => {
                  const protocol = event.target.value as Host["protocol"];
                  setPort(String(portFor(Number(port), value.protocol, protocol)));
                  set({ protocol });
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
                    onChange={(event) => set({ jumpHostId: event.target.value || null })}
                  >
                    <option value="">{t.form.noJump}</option>
                    {groups
                      .flatMap(({ hosts }) => hosts)
                      .filter((other) => other.id !== host?.id && !isFtp(other))
                      .map(({ id, name }) => (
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
                    onChange={(event) => set({ authMethod: event.target.value as Host["authMethod"] })}
                  >
                    {(["AGENT", "KEY", "PASSWORD"] as const).map((method) => (
                      <option key={method} value={method}>
                        {t.form.authMethods[method]}
                      </option>
                    ))}
                  </select>
                </label>
              </>
            )}
            {!ftp &&
              value.authMethod === "KEY" &&
              text("privateKeyPath", t.form.keyPath, true, "~/.ssh/id_ed25519")}
            <HostSecrets
              host={host}
              draft={draft}
              ftp={ftp}
              onDraft={onTouch}
              onError={showError}
            />
            <label>
              {t.form.environment}
              <select
                className="field"
                name="environment"
                value={value.environment}
                onChange={(event) =>
                  set({ environment: event.target.value as Host["environment"] })
                }
              >
                {(["NONE", "DEV", "STAGING", "PROD"] as const).map((environment) => (
                  <option key={environment} value={environment}>
                    {t.form.environments[environment]}
                  </option>
                ))}
              </select>
            </label>
            <label>
              {t.form.sensitive}
              <select
                className="field"
                name="sensitive"
                value={String(value.sensitive)}
                onChange={({ target }) =>
                  set({ sensitive: target.value === "null" ? null : target.value === "true" })
                }
              >
                <option value="null">{t.form.sensitiveAuto}</option>
                <option value="true">{t.form.yes}</option>
                <option value="false">{t.form.no}</option>
              </select>
            </label>
            {text("initialDirectory", t.form.directory)}
            <label className="wide">
              {t.form.notes}
              <textarea
                className="field"
                name="notes"
                rows={3}
                value={value.notes ?? ""}
                onChange={(event) => set({ notes: event.target.value })}
              />
            </label>
          </div>
        </div>
        {/* Di luar bagian yang bisa digulir, supaya selalu terlihat. */}
        {error && <p role="alert">{error}</p>}
        <div className="detail-actions">
          <button type="button" className="button cancel" disabled={saving} onClick={onCancel}>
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
