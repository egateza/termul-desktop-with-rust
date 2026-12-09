import { useEffect, useRef, useState } from "react";
import { useMessages } from "./i18n";
import { type NetworkStatus, networkCheck } from "./ipc";
import { clockText, networkLook, nextCheckMs, OFFLINE_PERIOD_MS, SLOW_MS, timeText } from "./status";

interface Props {
  onError: (reason: unknown) => void;
}

/**
 * Panel paling bawah window, selalu tampil seperti versi Java: status internet, lalu tanggal dan jam komputer ini di
 * kanan. Pemeriksaannya dilakukan Rust; di sini hanya jadwal dan tampilannya.
 */
export function StatusBar({ onError }: Props) {
  const t = useMessages().statusBar;
  return (
    <footer className="status-bar" aria-label={t.label}>
      <NetworkIndicator onError={onError} />
      <span className="status-divider" aria-hidden="true" />
      <Clock />
    </footer>
  );
}

function NetworkIndicator({ onError }: Props) {
  const t = useMessages().statusBar;
  const [status, setStatus] = useState<NetworkStatus | null>(null);
  const [checkedAt, setCheckedAt] = useState<Date | null>(null);
  /** Pemeriksaan yang diminta lewat klik sedang berjalan. */
  const [checking, setChecking] = useState(false);
  const checkNow = useRef<() => void>(null);

  useEffect(() => {
    // Hasil pemeriksaan lama diabaikan kalau sudah ada yang lebih baru, misalnya setelah diklik.
    let generation = 0;
    let timer = 0;
    const check = () => {
      const mine = ++generation;
      window.clearTimeout(timer);
      networkCheck().then(
        (result) => {
          if (mine === generation) {
            setStatus(result);
            setCheckedAt(new Date());
            setChecking(false);
            timer = window.setTimeout(check, nextCheckMs(result));
          }
        },
        (reason: unknown) => {
          if (mine === generation) {
            setChecking(false);
            onError(reason);
            timer = window.setTimeout(check, OFFLINE_PERIOD_MS);
          }
        },
      );
    };
    checkNow.current = check;
    check();
    return () => {
      generation++;
      window.clearTimeout(timer);
    };
  }, [onError]);

  const look = networkLook(checking ? null : status);
  const time = checkedAt ? timeText(checkedAt) : "";
  const tip =
    look === "checking" || !status
      ? t.tipChecking
      : status.kind === "online"
        ? [t.tipOnline(status.target, status.latencyMs, time), status.latencyMs >= SLOW_MS ? t.tipSlow : ""]
            .filter(Boolean)
            .join(" ")
        : t.tipOffline(status.tried, time, OFFLINE_PERIOD_MS / 1000);
  return (
    <button
      type="button"
      className="status-network"
      data-look={look}
      aria-label={t.network}
      data-tip={`${tip} ${t.tipHint}`}
      onClick={() => {
        setChecking(true);
        checkNow.current?.();
      }}
    >
      <span className="status-dot" aria-hidden="true" />
      {look === "checking" || !status
        ? t.checking
        : status.kind === "online"
          ? t.latency(status.latencyMs)
          : t.offline}
    </button>
  );
}

function Clock() {
  const { locale } = useMessages();
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    let timer = 0;
    // Diperbarui tepat saat detik berganti, bukan setiap 1000 ms sejak dibuka.
    const tick = () => {
      const date = new Date();
      setNow(date);
      timer = window.setTimeout(tick, 1000 - date.getMilliseconds());
    };
    tick();
    return () => window.clearTimeout(timer);
  }, []);
  return (
    <time className="status-clock" dateTime={now.toISOString()}>
      {clockText(now, locale)}
    </time>
  );
}
