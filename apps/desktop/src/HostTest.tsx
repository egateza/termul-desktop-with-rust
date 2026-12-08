import { useEffect, useState } from "react";
import { type StepMark, testView } from "./hostTestSteps";
import { useMessages } from "./i18n";
import { Icon, type IconName } from "./icons";
import type { HostTestResult, ReachedHost } from "./ipc";

const SYMBOLS: Record<StepMark, IconName> = {
  pending: "more",
  running: "loading",
  ok: "success",
  warn: "warning",
  fail: "error",
};

/**
 * Setiap langkah tampil paling sedikit selama ini, dalam ms. Server di jaringan lokal menjawab dalam beberapa ms, dan
 * tanpa jeda semua langkah terlihat selesai sekaligus.
 */
export const STEP_MS = 450;

interface Props {
  /** Server di rute, dari jump host terjauh. */
  hops: string[];
  /** Server yang sudah tercapai, menurut kemajuan dari Rust. */
  reached: ReachedHost[];
  /** `null` = masih berjalan. */
  result: HostTestResult | null;
  username: string;
  /** Ada password sudo atau root yang tersimpan. */
  hasSudo: boolean;
  onDismiss: () => void;
}

export function HostTest({ hops, reached, result, username, hasSudo, onDismiss }: Props) {
  const t = useMessages().test;
  // Berapa banyak kemajuan yang sudah ditampilkan: server yang tercapai, lalu hasil akhirnya.
  const available = (result?.reached ?? reached).length + (result ? 1 : 0);
  const [shown, setShown] = useState(0);
  useEffect(() => {
    if (shown >= available) {
      return;
    }
    const timer = window.setTimeout(() => setShown((count) => count + 1), STEP_MS);
    return () => window.clearTimeout(timer);
  }, [shown, available]);

  const allReached = result?.reached ?? reached;
  const visibleReached = allReached.slice(0, shown);
  const finished = result !== null && shown > allReached.length;
  const view = testView(t, {
    hops,
    reached: visibleReached,
    result: finished ? result : null,
    username,
    hasSudo,
  });

  return (
    <div className="host-test" role="status" aria-busy={!finished}>
      <div className="host-test-title" data-mark={view.title?.mark}>
        <strong>{view.title?.text ?? t.running}</strong>
        {finished && (
          <button type="button" className="plain" aria-label={t.dismiss} onClick={onDismiss}>
            <Icon name="close" />
          </button>
        )}
      </div>
      <ul>
        {view.steps.map(({ mark, text }) => (
          <li key={text} data-mark={mark}>
            <span>
              <Icon name={SYMBOLS[mark]} />
            </span>
            {text}
          </li>
        ))}
      </ul>
    </div>
  );
}
