import { type ReactNode, useEffect, useRef } from "react";
import { useMessages } from "./i18n";
import { Icon, type IconName } from "./icons";
import type { SessionNotice } from "./ipc";

interface ToastProps {
  title?: string;
  message: string;
  failed: boolean;
  /** Hilang sendiri saat progress bar habis. */
  expires: boolean;
  /** Lama sebelum hilang, dalam ms. Bawaannya `TOAST_MS`. */
  duration?: number;
  /** Bawaannya mengikuti `failed`. */
  icon?: IconName;
  onDismiss: () => void;
  /** Tombol aksi. */
  children?: ReactNode;
}

// Fokus tetap di terminal, supaya Enter masih menyambung lagi.
const keepFocus = (event: { preventDefault: () => void }) => event.preventDefault();

/** Lama notifikasi yang hilang sendiri, dalam ms. */
const TOAST_MS = 8000;
/** Kegagalan koneksi dibiarkan lebih lama, supaya kegagalan di tab belakang tidak terlewat. */
const FAILURE_MS = 30_000;

/**
 * Progress bar sekaligus timer notifikasi. Memakai Web Animations, bukan animasi CSS: animasi CSS mulai lagi dari awal
 * setiap kali elemennya dipindah, padahal wadah notifikasi dipindah ke dialog yang sedang terbuka (lihat `ToastHost`).
 * Berhenti selagi notifikasinya ditunjuk mouse atau tombolnya difokus.
 */
function useTimer(expires: boolean, duration: number, onDismiss: () => void) {
  const bar = useRef<HTMLDivElement>(null);
  const timer = useRef<Animation | null>(null);
  const dismiss = useRef(onDismiss);
  dismiss.current = onDismiss;

  useEffect(() => {
    if (!expires || !bar.current) {
      return;
    }
    const animation = bar.current.animate([{ transform: "scaleX(1)" }, { transform: "scaleX(0)" }], {
      duration,
      fill: "forwards",
    });
    animation.onfinish = () => dismiss.current();
    timer.current = animation;
    return () => {
      animation.cancel();
      timer.current = null;
    };
  }, [expires, duration]);

  const hold = (held: boolean) => {
    const animation = timer.current;
    if (animation?.playState === "finished") {
      return;
    }
    if (held) {
      animation?.pause();
    } else {
      animation?.play();
    }
  };
  return { bar, hold };
}

export function Toast(props: ToastProps) {
  const { title, message, failed, expires, duration = TOAST_MS, icon, onDismiss, children } = props;
  const t = useMessages();
  const { bar, hold } = useTimer(expires, duration, onDismiss);
  return (
    <div
      className={failed ? "toast failed" : "toast"}
      role={failed ? "alert" : "status"}
      onMouseEnter={() => hold(true)}
      onMouseLeave={(event) => hold(event.currentTarget.contains(document.activeElement))}
      onFocus={() => hold(true)}
      onBlur={(event) => hold(event.currentTarget.contains(event.relatedTarget) || event.currentTarget.matches(":hover"))}
    >
      <Icon name={icon ?? (failed ? "error" : "info")} />
      {title && <strong>{title}</strong>}
      <p>{message}</p>
      <button
        type="button"
        className="toast-close"
        aria-label={title ? t.toast.dismissFor(title) : t.toast.dismiss}
        onMouseDown={keepFocus}
        onClick={onDismiss}
      >
        <Icon name="close" size={14} />
      </button>
      {children && <div className="toast-actions">{children}</div>}
      {expires && <div ref={bar} className="toast-timer" aria-hidden="true" />}
    </div>
  );
}

interface SessionToastProps {
  hostName: string;
  notice: SessionNotice;
  /** Kosong kalau tab-nya sedang tampil. */
  onShowTab: (() => void) | undefined;
  onShowLog: () => void;
  onDismiss: () => void;
}

/**
 * Kegagalan koneksi bertahan 30 detik, di tab mana pun: kalau lamanya bergantung pada tab yang sedang dibuka, timer-nya
 * mulai lagi setiap pindah tab. Peringatan keamanan, misalnya host key berubah, tidak hilang sendiri.
 */
export function SessionToast(props: SessionToastProps) {
  const { hostName, notice, onShowTab, onShowLog, onDismiss } = props;
  const t = useMessages();
  const failed = notice.severity !== "info";
  return (
    <Toast
      title={hostName}
      message={notice.message}
      failed={failed}
      icon={notice.severity === "security" ? "warning" : undefined}
      expires={notice.severity !== "security"}
      duration={failed ? FAILURE_MS : TOAST_MS}
      onDismiss={onDismiss}
    >
      {(failed || onShowTab) && (
        <>
          {onShowTab && (
            <button type="button" className="button" onClick={onShowTab}>
              <Icon name="terminal" />
              {t.toast.showTab}
            </button>
          )}
          {failed && (
            <button type="button" className="button" onMouseDown={keepFocus} onClick={onShowLog}>
              <Icon name="file-text" />
              {t.toast.showLog}
            </button>
          )}
        </>
      )}
    </Toast>
  );
}
