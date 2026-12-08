import type { ReactNode } from "react";
import { useMessages } from "./i18n";
import { Icon, type IconName } from "./icons";
import type { SessionNotice } from "./ipc";

interface ToastProps {
  title?: string;
  message: string;
  failed: boolean;
  /** Hilang sendiri saat progress bar habis. */
  expires: boolean;
  /** Bawaannya mengikuti `failed`. */
  icon?: IconName;
  onDismiss: () => void;
  /** Tombol aksi. */
  children?: ReactNode;
}

// Fokus tetap di terminal, supaya Enter masih menyambung lagi.
const keepFocus = (event: { preventDefault: () => void }) => event.preventDefault();

export function Toast({ title, message, failed, expires, icon, onDismiss, children }: ToastProps) {
  const t = useMessages();
  return (
    <div className={failed ? "toast failed" : "toast"} role={failed ? "alert" : "status"}>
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
      {/* Animasinya sekaligus timer: lama dan jedanya diatur di styles.css. */}
      {expires && <div className="toast-timer" aria-hidden="true" onAnimationEnd={onDismiss} />}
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

/** Kegagalan di tab belakang dan peringatan keamanan tidak hilang sendiri, supaya tidak terlewat. */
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
      expires={!failed || (notice.severity === "error" && !onShowTab)}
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
