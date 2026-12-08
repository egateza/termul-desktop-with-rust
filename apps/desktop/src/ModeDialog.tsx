import { useEffect, useId, useRef, useState } from "react";
import { closeOnEscape } from "./dialogs";
import { applyBits, commonBits, formatMode, MODE_BITS, parseMode, printable } from "./files";
import { useMessages } from "./i18n";
import type { RemoteEntry } from "./ipc";

interface Props {
  /** Nama yang ditampilkan di judul: satu nama, atau jumlahnya. */
  name: string;
  entries: RemoteEntry[];
  /** Satu panggilan per mode baru. Dialog tetap terbuka dengan pesannya kalau gagal. */
  onSubmit: (changes: { entries: RemoteEntry[]; mode: number }[]) => Promise<unknown>;
  onClose: () => void;
}

/** `null` = berbeda di antara file yang dipilih, dan tidak diubah. */
type Bits = Map<number, boolean | null>;

const WHO = ["owner", "group", "others"] as const;
const WHAT = ["read", "write", "execute"] as const;
const SPECIAL = [
  ["setuid", 0o4000],
  ["setgid", 0o2000],
  ["sticky", 0o1000],
] as const;

interface CheckProps {
  value: boolean | null;
  label: string;
  onChange: (next: boolean) => void;
}

function Check({ value, label, onChange }: CheckProps) {
  const box = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (box.current) {
      box.current.indeterminate = value === null;
    }
  }, [value]);
  return (
    <input
      ref={box}
      type="checkbox"
      aria-label={label}
      checked={value === true}
      onChange={(event) => onChange(event.target.checked)}
    />
  );
}

/** Izin dengan centang, untuk user yang belum hafal angka oktal. Angka oktalnya tetap ada dan selalu sama. */
export function ModeDialog({ name, entries, onSubmit, onClose }: Props) {
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const octalId = useId();
  const [bits, setBits] = useState<Bits>(() => commonBits(entries.map((entry) => entry.mode)));
  const [octal, setOctal] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const known = [...bits.values()].every((value) => value !== null);
  const shownOctal = known ? (applyBits(0, bits) ?? 0).toString(8).padStart(3, "0") : "";
  useEffect(() => {
    setOctal(shownOctal);
  }, [shownOctal]);
  useEffect(() => {
    dialog.current?.showModal();
    dialog.current?.querySelector<HTMLInputElement>("input[type=checkbox]")?.focus();
  }, []);

  const folders = entries.every((entry) => entry.kind === "directory");
  const files = entries.every((entry) => entry.kind !== "directory");
  const execute = folders ? t.mode.enter : files ? t.mode.execute : t.mode.executeOrEnter;
  const [single] = entries;
  const owner = entries.length === 1 && single?.owner ? printable(single.owner) : null;
  const group = entries.length === 1 && single?.group ? printable(single.group) : null;
  const who = {
    owner: owner ? t.mode.ownerNamed(owner) : t.mode.owner,
    group: group ? t.mode.groupNamed(group) : t.mode.group,
    others: t.mode.others,
  };
  const what = { read: t.mode.read, write: t.mode.write, execute };

  const changes = () => {
    const byMode = new Map<number, RemoteEntry[]>();
    for (const entry of entries) {
      const mode = applyBits(entry.mode, bits);
      if (mode === null) {
        return null;
      }
      if (mode !== entry.mode) {
        byMode.set(mode, [...(byMode.get(mode) ?? []), entry]);
      }
    }
    return [...byMode].map(([mode, changed]) => ({ entries: changed, mode }));
  };
  const planned = changes();
  const set = (bit: number, value: boolean) => setBits((old) => new Map(old).set(bit, value));
  const othersWrite = bits.get(0o2) === true;

  const escape = closeOnEscape(() => dialog.current?.close());
  return (
    <dialog
      ref={dialog}
      className="modal mode-dialog"
      aria-label={t.files.modeTitle}
      tabIndex={escape.tabIndex}
      onKeyDown={(event) => {
        // Panel file di bawahnya punya shortcut sendiri.
        event.stopPropagation();
        escape.onKeyDown(event);
      }}
      onClose={onClose}
    >
      <h1>{t.mode.title(name)}</h1>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (busy || planned === null) {
            return;
          }
          if (planned.length === 0) {
            dialog.current?.close();
            return;
          }
          setBusy(true);
          setError(null);
          onSubmit(planned).then(
            () => dialog.current?.close(),
            (reason: unknown) => {
              setError(printable(String(reason)));
              setBusy(false);
            },
          );
        }}
      >
        <table className="mode-table">
          <thead>
            <tr>
              <th />
              {WHAT.map((kind) => (
                <th key={kind} scope="col">
                  {what[kind]}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {WHO.map((person, row) => (
              <tr key={person}>
                <th scope="row">
                  {who[person]}
                  <small>{t.mode.whoHint[person]}</small>
                </th>
                {WHAT.map((kind, column) => {
                  const bit = 0o400 >> (row * 3 + column);
                  return (
                    <td key={kind}>
                      <Check
                        value={bits.get(bit) ?? null}
                        label={`${who[person]}: ${what[kind]}`}
                        onChange={(value) => set(bit, value)}
                      />
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
        <details className="mode-special">
          <summary>{t.mode.special}</summary>
          {SPECIAL.map(([kind, bit]) => (
            <label key={kind}>
              <Check
                value={bits.get(bit) ?? null}
                label={t.mode.specials[kind]}
                onChange={(value) => set(bit, value)}
              />
              <span>
                {t.mode.specials[kind]}
                <small>{t.mode.specialHints[kind]}</small>
              </span>
            </label>
          ))}
        </details>
        <div className="mode-octal">
          <label htmlFor={octalId}>{t.mode.octal}</label>
          <input
            id={octalId}
            className="field"
            spellCheck={false}
            autoComplete="off"
            placeholder={known ? undefined : t.mode.mixed}
            value={octal}
            onChange={(event) => {
              setOctal(event.target.value);
              const parsed = parseMode(event.target.value);
              if (parsed !== null) {
                setBits(new Map(MODE_BITS.map((bit) => [bit, (parsed & bit) !== 0])));
              }
            }}
          />
          <code>{known ? formatMode(applyBits(0, bits) ?? 0) : t.mode.mixedShort}</code>
        </div>
        {othersWrite && (
          <p className="mode-warning" role="alert">
            {t.mode.othersWrite}
          </p>
        )}
        {planned === null && <p className="muted">{t.mode.unknown}</p>}
        <p className="muted">{entries.length > 1 && !known ? t.mode.multiple : t.files.modeHint}</p>
        {error && <p role="alert">{error}</p>}
        <div className="form-actions">
          <button type="submit" className="button primary" disabled={busy || planned === null}>
            {t.common.save}
          </button>
          <button type="button" className="button cancel" onClick={() => dialog.current?.close()}>
            {t.common.cancel}
          </button>
        </div>
      </form>
    </dialog>
  );
}
