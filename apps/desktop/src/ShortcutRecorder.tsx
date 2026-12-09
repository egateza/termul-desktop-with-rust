import { type KeyboardEvent, useState } from "react";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import { type Action, comboOf, comboProblem, DEFAULT_SHORTCUTS, withShortcut } from "./shortcuts";

interface Props {
  action: Action;
  label: string;
  /** Shortcut yang berlaku untuk semua aksi, untuk memeriksa bentrokan. */
  bindings: Readonly<Record<Action, string>>;
  /** Pilihan user yang tersimpan. */
  custom: Readonly<Record<string, string>>;
  /** Dinonaktifkan: kombinasinya tetap tampil dan tersimpan, tetapi tidak dijalankan. */
  disabled: boolean;
  onChange: (custom: Record<string, string>) => void;
  onDisabled: (disabled: boolean) => void;
}

/**
 * Tombol yang merekam kombinasi baru: klik, lalu tekan kombinasinya. Esc membatalkan, dan Backspace atau Delete
 * menghapus kombinasinya. Kombinasi yang bentrok ditolak dengan alasannya. Sakelar di ujung menonaktifkan shortcut
 * tanpa menghapus kombinasinya.
 */
export function ShortcutRecorder({ action, label, bindings, custom, disabled, onChange, onDisabled }: Props) {
  const t = useMessages().shortcuts;
  const [recording, setRecording] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const current = bindings[action];
  const changed = action in custom;

  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (!recording) {
      return;
    }
    // Tombol ini tidak boleh ikut menutup dialog atau menjalankan shortcut lain.
    event.preventDefault();
    event.stopPropagation();
    const plain = !event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey;
    if (plain && event.key === "Escape") {
      setRecording(false);
      setProblem(null);
      return;
    }
    if (plain && (event.key === "Backspace" || event.key === "Delete")) {
      onChange(withShortcut(custom, action, ""));
      setRecording(false);
      setProblem(null);
      return;
    }
    const combo = comboOf(event.nativeEvent);
    if (!combo) {
      return;
    }
    const found = comboProblem(bindings, action, combo);
    if (found) {
      setProblem(
        found.kind === "taken"
          ? t.problems.taken(combo, t.actions[found.by])
          : found.kind === "reserved"
            ? t.problems.reserved(combo)
            : t.problems.needsModifier,
      );
      return;
    }
    onChange(withShortcut(custom, action, combo));
    setRecording(false);
    setProblem(null);
  };

  return (
    <span className="shortcut-recorder">
      {problem && (
        <span className="shortcut-problem" role="alert">
          {problem}
        </span>
      )}
      <button
        type="button"
        className="button shortcut-key"
        data-action={action}
        data-recording={recording || undefined}
        data-disabled={disabled || undefined}
        aria-label={t.change(label)}
        onClick={(event) => {
          // Klik pada judul baris diteruskan <label> ke tombol ini tanpa memindahkan fokus, padahal tombolnya harus
          // difokus supaya menerima kombinasi yang ditekan.
          event.currentTarget.focus();
          setRecording(true);
        }}
        onKeyDown={onKeyDown}
        onBlur={() => {
          setRecording(false);
          setProblem(null);
        }}
      >
        {recording ? t.recording : current ? <kbd>{current}</kbd> : <span className="muted">{t.none}</span>}
      </button>
      <button
        type="button"
        className="button icon-only shortcut-reset"
        aria-label={t.reset(DEFAULT_SHORTCUTS[action])}
        data-tip={t.reset(DEFAULT_SHORTCUTS[action])}
        disabled={!changed}
        onClick={() => {
          onChange(withShortcut(custom, action, null));
          setProblem(null);
        }}
      >
        <Icon name="refresh" />
      </button>
      {/* Ikon menunjukkan keadaannya sekarang, seperti sakelar. */}
      <button
        type="button"
        role="switch"
        className="button icon-only shortcut-enabled"
        aria-label={t.enable(label)}
        aria-checked={!disabled}
        data-tip={disabled ? t.disabled : t.enabled}
        onClick={() => onDisabled(!disabled)}
      >
        <Icon name={disabled ? "disable" : "enable"} />
      </button>
    </span>
  );
}
