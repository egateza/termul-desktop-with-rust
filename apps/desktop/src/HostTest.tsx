import { useMessages } from "./i18n";
import { Icon, type IconName } from "./icons";
import type { HostTestResult } from "./ipc";

type Mark = "ok" | "warn" | "fail";
const SYMBOLS: Record<Mark, IconName> = { ok: "success", warn: "warning", fail: "error" };

interface Props {
  /** `null` = masih berjalan. */
  result: HostTestResult | null;
  username: string;
  /** Ada password sudo atau root yang tersimpan. */
  hasSudo: boolean;
  onDismiss: () => void;
}

export function HostTest({ result, username, hasSudo, onDismiss }: Props) {
  const t = useMessages().test;
  if (!result) {
    return (
      <div className="host-test" role="status">
        <p className="muted">{t.running}</p>
      </div>
    );
  }

  const { reached, outcome } = result;
  const lines: [Mark, string][] = reached.map(({ address, millis }) => [
    "ok",
    t.reached(address, millis),
  ]);
  if (reached.length > 0) {
    lines.push(["ok", t.hostKeyKnown]);
  }
  let mark: Mark = "warn";
  let title = t.notTested;
  switch (outcome.kind) {
    case "signedIn":
      mark = "ok";
      title = t.works;
      lines.push(["ok", t.signedIn(username, outcome.password)], ["ok", t.closed]);
      if (hasSudo) {
        lines.push(["warn", t.sudoNotTested]);
      }
      break;
    case "newHostKey":
      lines.push(["warn", t.newHostKey(outcome.host, outcome.fingerprint)]);
      break;
    case "secretMissing":
      lines.push(["warn", t.secretMissing(outcome.address)]);
      break;
    case "failed":
      mark = "fail";
      title = t.failed[outcome.stage];
      lines.push(["fail", outcome.message], ["warn", t.hints[outcome.stage]]);
  }

  return (
    <div className="host-test" role="status">
      <div className="host-test-title" data-mark={mark}>
        <strong>{title}</strong>
        <button type="button" className="plain" aria-label={t.dismiss} onClick={onDismiss}>
          <Icon name="close" />
        </button>
      </div>
      <ul>
        {lines.map(([kind, text]) => (
          <li key={text} data-mark={kind}>
            <span>
              <Icon name={SYMBOLS[kind]} />
            </span>
            {text}
          </li>
        ))}
      </ul>
    </div>
  );
}
