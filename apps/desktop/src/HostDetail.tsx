import { useEffect, useState } from "react";
import { address, isFtp, osLabel, sshCommand, USER_SECRETS } from "./hosts";
import { KnownHostsDialog } from "./KnownHostsDialog";
import { HostTest } from "./HostTest";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import {
  forgetFtpsCertificate,
  type Host,
  type HostList,
  type HostTestProgress,
  type HostTestResult,
  type ReachedHost,
  listSecrets,
  type SecretKind,
  type ShellChoice,
  stopHostTest,
  testHost,
} from "./ipc";

interface TestState {
  /** Membedakan tes yang diulang, supaya tampilannya mulai dari awal lagi. */
  started: number;
  hops: string[];
  reached: ReachedHost[];
  result: HostTestResult | null;
}

const newTest = (): TestState => ({ started: Date.now(), hops: [], reached: [], result: null });

interface Props {
  list: HostList;
  hosts: Host[];
  selected: Host[];
  onFavorite: (host: Host) => void;
  onConnect: (hosts: Host[]) => void;
  onEdit: (host: Host) => void;
  onDuplicate: (host: Host) => void;
  onDelete: (hosts: Host[]) => void;
  onMove: (hosts: Host[], group: string) => void;
  onError: (reason: unknown) => void;
  onNotify: (text: string) => void;
  /** Kunci host dan shell yang dinonaktifkan (lihat `shellKey`). */
  disabled: readonly string[];
  onDisabled: (hosts: Host[], disabled: boolean) => void;
}

/** Menonaktifkan atau mengaktifkan lagi host atau shell; yang nonaktif tidak tampil di panel host. */
function DisableButton({ disabled, onToggle }: { disabled: boolean; onToggle: () => void }) {
  const t = useMessages();
  return (
    <button
      type="button"
      className="button disable"
      data-tip={disabled ? undefined : t.manager.disableTip}
      onClick={onToggle}
    >
      <Icon name={disabled ? "enable" : "disable"} />
      {disabled ? t.manager.enable : t.manager.disable}
    </button>
  );
}

/** Terminal lokal hanya bisa dibuka dan dinonaktifkan; daftarnya berasal dari shell yang terpasang. */
export function ShellDetail(props: {
  shell: ShellChoice | undefined;
  disabled: boolean;
  onOpen: (shell: ShellChoice) => void;
  onDisabled: (shell: ShellChoice, disabled: boolean) => void;
}) {
  const { shell, disabled } = props;
  const t = useMessages();
  if (!shell) {
    return <section className="manager-detail muted">{t.manager.noShells}</section>;
  }
  return (
    <section className="manager-detail">
      <div className="detail-content">
        <h2>{shell.name}</h2>
        <p className="muted">{t.panel.localTerminals}</p>
        {disabled && <p className="disabled-note">{t.manager.disabledNote}</p>}
        <code>{shell.program}</code>
        <p className="muted">{t.manager.shellHint}</p>
      </div>
      <div className="detail-actions">
        <button
          type="button"
          className="button primary connect"
          data-tip="Enter"
          onClick={() => props.onOpen(shell)}
        >
          <Icon name="terminal" />
          {t.manager.openShell}
        </button>
        <DisableButton disabled={disabled} onToggle={() => props.onDisabled(shell, !disabled)} />
      </div>
    </section>
  );
}

export function HostDetail(props: Props) {
  const { selected } = props;
  const t = useMessages();
  const [first] = selected;
  if (!first) {
    return <section className="manager-detail muted">{t.manager.nothingSelected}</section>;
  }
  return selected.length === 1 ? (
    <OneHost key={first.id} {...props} host={first} />
  ) : (
    <ManyHosts {...props} />
  );
}

function OneHost({ host, list, hosts, onError, ...actions }: Props & { host: Host }) {
  const t = useMessages();
  /** `null` = belum terbaca, atau vault-nya tidak bisa dibaca. */
  const [secrets, setSecrets] = useState<SecretKind[] | null>(null);
  useEffect(() => {
    let mounted = true;
    const show = (kinds: SecretKind[] | null) => mounted && setSecrets(kinds);
    const own = listSecrets(host.id);
    const { userId } = host;
    const used = userId
      ? Promise.all([listSecrets(userId), own]).then(([shared, kinds]) => [
          ...shared.filter((kind) => USER_SECRETS.includes(kind)),
          ...kinds.filter((kind) => !USER_SECRETS.includes(kind)),
        ])
      : own;
    used.then(show, () => show(null));
    return () => {
      mounted = false;
    };
  }, [host.id, host.userId]);

  const [keysOpen, setKeysOpen] = useState(false);
  /** `result` null = tes masih berjalan. `hops` dan `reached` adalah kemajuannya sejauh ini. */
  const [test, setTest] = useState<TestState | null>(null);
  const testing = test?.result === null;
  useEffect(() => {
    if (!testing) {
      return;
    }
    let mounted = true;
    const onProgress = (progress: HostTestProgress) => {
      if (!mounted) {
        return;
      }
      setTest((current) => {
        if (!current || current.result) {
          return current;
        }
        return progress.kind === "route"
          ? { ...current, hops: progress.hops }
          : { ...current, reached: [...current.reached, progress] };
      });
    };
    testHost(host.id, onProgress).then(
      (result) => mounted && setTest((current) => current && { ...current, result }),
      (reason: unknown) => {
        if (mounted) {
          setTest(null);
          onError(reason);
        }
      },
    );
    return () => {
      mounted = false;
      // Juga saat host lain dipilih atau dialognya ditutup, supaya koneksinya tidak dibiarkan berjalan.
      void stopHostTest(host.id);
    };
  }, [host.id, testing, onError]);

  const starred = list.favorites.includes(host.id);
  const ftp = isFtp(host);
  const off = actions.disabled.includes(host.id);
  const rank = list.recent.indexOf(host.id);
  const jump = hosts.find(({ id }) => id === host.jumpHostId);
  const usedBy = hosts.filter(({ jumpHostId }) => jumpHostId === host.id);
  const stored = secrets?.map((kind) => t.manager.secretNames[kind]).join(", ");
  const facts: [label: string, value: string | null][] = [
    [t.form.protocol, t.form.protocols[host.protocol]],
    [t.form.auth, t.form.authMethods[host.authMethod]],
    [t.users.profile, list.users.find(({ id }) => id === host.userId)?.name ?? null],
    [t.manager.secrets, secrets ? stored || t.manager.noSecrets : "–"],
    [t.form.jump, ftp ? null : (jump?.name ?? t.manager.noJump)],
    [t.manager.usedBy, usedBy.map(({ name }) => name).join(", ")],
    [t.form.directory, host.initialDirectory ?? t.manager.homeDirectory],
    // OS hanya dideteksi lewat SSH.
    [t.manager.os, host.os ? osLabel(host.os) : ftp ? null : t.manager.osUnknown],
    [t.form.environment, t.form.environments[host.environment]],
    [t.form.sensitive, host.guarded ? t.manager.sensitiveOn : t.form.no],
    [t.manager.notes, host.notes],
  ];

  return (
    <section className="manager-detail">
      <div className="detail-content">
        <div className="detail-title">
          <h2>{host.name}</h2>
          <button
            type="button"
            className="plain star"
            data-on={starred || undefined}
            aria-label={starred ? t.manager.removeFavorite : t.manager.addFavorite}
            onClick={() => actions.onFavorite(host)}
          >
            <Icon name="favorite" size={20} />
          </button>
        </div>
        <p className="muted">
          {host.group || t.common.ungrouped} · {t.manager.recentRank(rank < 0 ? null : rank + 1)}
        </p>
        {off && <p className="disabled-note">{t.manager.disabledNote}</p>}
        <h3>{t.manager.connection}</h3>
        <code>{sshCommand(host, hosts)}</code>
        <dl>
          {facts.map(
            ([label, value]) =>
              value && (
                <div key={label}>
                  <dt>{label}</dt>
                  <dd>{value}</dd>
                </div>
              ),
          )}
        </dl>
      </div>
      {test && (
        <HostTest
          key={test.started}
          hops={test.hops}
          reached={test.reached}
          result={test.result}
          username={host.username}
          hasSudo={!!secrets?.some((kind) => kind === "sudo" || kind === "root")}
          onDismiss={() => setTest(null)}
        />
      )}
      <div className="detail-actions">
        <button
          type="button"
          className="button primary connect"
          data-tip="Enter"
          onClick={() => actions.onConnect([host])}
        >
          <Icon name={ftp ? "sftp" : "terminal"} />
          {t.manager.connect}
        </button>
        {!ftp && (
          <>
            <button
              type="button"
              className="button test"
              data-tip={t.test.tip}
              disabled={testing}
              onClick={() => setTest(newTest())}
            >
              <Icon name="check" />
              {t.test.button}
            </button>
            <button type="button" className="button" data-tip={t.knownHosts.tip} onClick={() => setKeysOpen(true)}>
              <Icon name="fingerprint" />
              {t.knownHosts.button}
            </button>
          </>
        )}
        {ftp && host.protocol !== "FTP" && (
          <button
            type="button"
            className="button"
            data-tip={t.ftps.forgetTip}
            onClick={() =>
              forgetFtpsCertificate(host.id).then(
                (forgotten) => forgotten && actions.onNotify(t.ftps.forgotten),
                onError,
              )
            }
          >
            <Icon name="fingerprint" />
            {t.ftps.forget}
          </button>
        )}
        <button type="button" className="button edit" data-tip="F2" onClick={() => actions.onEdit(host)}>
          <Icon name="edit" />
          {t.common.edit}
        </button>
        <button
          type="button"
          className="button duplicate"
          data-tip="Ctrl+D"
          onClick={() => actions.onDuplicate(host)}
        >
          <Icon name="copy" />
          {t.manager.duplicate}
        </button>
        <DisableButton disabled={off} onToggle={() => actions.onDisabled([host], !off)} />
        <button
          type="button"
          className="button danger"
          data-tip="Del"
          onClick={() => actions.onDelete([host])}
        >
          <Icon name="delete" />
          {t.common.delete}
        </button>
      </div>
      {keysOpen && <KnownHostsDialog host={host} onClose={() => setKeysOpen(false)} />}
    </section>
  );
}

function ManyHosts({ list, selected, onConnect, onDelete, onMove, disabled, onDisabled }: Props) {
  const t = useMessages();
  // Kalau semuanya sudah nonaktif, tombolnya mengaktifkan; selain itu menonaktifkan semuanya.
  const allOff = selected.every(({ id }) => disabled.includes(id));
  return (
    <section className="manager-detail">
      <div className="detail-content">
        <h2>{t.manager.selected(selected.length)}</h2>
        <p className="muted">{t.manager.selectedHint}</p>
        <ul>
          {selected.map((host) => (
            <li key={host.id}>
              {host.name} <span className="muted">{address(host)}</span>
            </li>
          ))}
        </ul>
        <label>
          {t.manager.moveTo}
          {/* Nama grup diberi awalan "/", supaya tidak bisa sama dengan "choose". */}
          <select
            className="field move"
            value="choose"
            onChange={(event) => onMove(selected, event.target.value.slice(1))}
          >
            <option value="choose" disabled>
              {t.manager.chooseGroup}
            </option>
            {list.groups
              .filter(({ name }) => name)
              .map(({ name }) => (
                <option key={name} value={`/${name}`}>
                  {name.replaceAll("/", " / ")}
                </option>
              ))}
            <option value="/">{t.common.ungrouped}</option>
          </select>
        </label>
      </div>
      <div className="detail-actions">
        <button type="button" className="button primary connect" onClick={() => onConnect(selected)}>
          <Icon name="terminal" />
          {t.manager.connectMany(selected.length)}
        </button>
        <DisableButton disabled={allOff} onToggle={() => onDisabled(selected, !allOff)} />
        <button type="button" className="button danger" onClick={() => onDelete(selected)}>
          <Icon name="delete" />
          {t.common.delete}
        </button>
      </div>
    </section>
  );
}
