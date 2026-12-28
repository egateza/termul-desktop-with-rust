import { useCallback, useState } from "react";
import { ConnectionFields } from "./ConnectionFields";
import { HostSecrets } from "./HostSecrets";
import { EMPTY_HOST, isFtp, jumpHostsFrom, USER_SECRETS, withUser } from "./hosts";
import { useMessages } from "./i18n";
import { discardDraft, type Host, type HostGroup, type HostInput, type SecretKind, type UserProfile } from "./ipc";

const SECRETS: SecretKind[] = ["login", "passphrase", "sudo", "root"];
/** FTP hanya login dengan password. */
const FTP_SECRETS: SecretKind[] = ["login"];

interface Props {
  /** `null` berarti host baru. */
  host: Host | null;
  /** Grup awal untuk host baru. */
  group: string;
  groups: HostGroup[];
  users: readonly UserProfile[];
  onManageUsers: () => void;
  /** `draft` menunjuk password yang diisi sebelum host baru disimpan. */
  onSave: (host: HostInput, draft: string) => Promise<void>;
  saving: boolean;
  /** Ada isian yang hilang kalau form ditinggalkan. */
  onTouch: () => void;
  onCancel: () => void;
}

type TextField = "name" | "group" | "initialDirectory";

/** Mengisi panel kanan pengelola host. Tidak ada kolom password: Rust memintanya lewat dialog native, dari tombol di HostSecrets. */
export function HostForm({ host, group, groups, users, onManageUsers, onSave, saving, onTouch, onCancel }: Props) {
  const t = useMessages();
  const [value, setValue] = useState<HostInput>(host ?? { ...EMPTY_HOST, group });
  const [port, setPort] = useState(String(value.port));
  const [error, setError] = useState<string | null>(null);
  const [draft] = useState(() => crypto.randomUUID());

  const showError = useCallback((reason: unknown) => setError(String(reason)), []);
  const ftp = isFtp(value);
  const shared = users.some(({ id }) => id === value.userId);
  const kinds = (ftp ? FTP_SECRETS : SECRETS).filter((kind) => !shared || !USER_SECRETS.includes(kind));

  const save = async () => {
    if (shared && !host) {
      // Terisi sebelum profil user dipilih: tidak dipakai, jadi tidak ikut disimpan.
      await Promise.all(USER_SECRETS.map((kind) => discardDraft(draft, kind)));
    }
    await onSave(withUser({ ...value, port: Number(port) }, users), draft);
  };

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
            save().catch(showError);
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
            <ConnectionFields
              value={value}
              port={port}
              onChange={set}
              onPort={(next) => {
                onTouch();
                setPort(next);
              }}
              jumpHosts={jumpHostsFrom(groups.flatMap(({ hosts }) => hosts), host?.id)}
              users={users}
              onManageUsers={onManageUsers}
            />
            {kinds.length > 0 && (
              <HostSecrets id={host?.id} draft={draft} kinds={kinds} onDraft={onTouch} onError={showError} />
            )}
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
