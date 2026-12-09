import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { crumbs, printable, typedPath } from "./files";

type Crumb = { name: string; path: string };
import { useMessages } from "./i18n";

/** Jeda klik satu kali, supaya klik dua kali untuk mengetik path tidak sempat membuka folder lebih dulu. */
const CLICK_DELAY = 250;

interface Props {
  /** Folder yang sedang tampil. `null` sebelum dimuat. */
  path: string | null;
  disabled: boolean;
  /** Bertambah setiap kali user meminta mengetik path, misalnya dengan Ctrl+L. */
  editRequest: number;
  /** `null` = folder awal. */
  onOpen: (path: string | null) => void;
  /** Selesai mengetik atau batal: fokus kembali ke daftar file. */
  onDone: () => void;
  /** Bagian-bagian path. Bawaannya path di server. */
  split?: (path: string) => Crumb[];
  /** Path dari yang diketik user. Bawaannya path di server. */
  resolve?: (current: string | null, typed: string) => string | null;
}

const serverPath = (current: string | null, typed: string) =>
  current ? typedPath(current, typed) : typed.trim() || null;

/** Path sebagai breadcrumb: klik sebuah bagian untuk membukanya, klik dua kali untuk mengetik path. */
export function PathBar(props: Props) {
  const { path, disabled, editRequest, onOpen, onDone, split = crumbs, resolve = serverPath } = props;
  const t = useMessages();
  const [editing, setEditing] = useState(false);
  const [typed, setTyped] = useState("");
  const bar = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const pending = useRef<number | undefined>(undefined);

  const startEditing = () => {
    window.clearTimeout(pending.current);
    if (!disabled) {
      setTyped(path ?? "");
      setEditing(true);
    }
  };
  const stopEditing = () => setEditing(false);

  // Hanya saat diminta lagi, bukan saat pertama dipasang.
  const lastRequest = useRef(editRequest);
  useEffect(() => {
    if (editRequest !== lastRequest.current) {
      lastRequest.current = editRequest;
      startEditing();
    }
  });
  useEffect(() => {
    if (editing) {
      field.current?.focus();
      field.current?.select();
    }
  }, [editing]);
  useEffect(() => () => window.clearTimeout(pending.current), []);
  // Bagian terakhir selalu terlihat.
  useLayoutEffect(() => {
    const element = bar.current;
    if (element) {
      element.scrollLeft = element.scrollWidth;
    }
  }, [path, editing]);

  if (editing) {
    return (
      <form
        className="file-path-form"
        onSubmit={(event) => {
          event.preventDefault();
          stopEditing();
          onOpen(resolve(path, typed));
          onDone();
        }}
      >
        <input
          ref={field}
          className="field file-path"
          aria-label={t.files.path}
          placeholder={t.files.path}
          spellCheck={false}
          autoComplete="off"
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
          onBlur={stopEditing}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.preventDefault();
              event.stopPropagation();
              stopEditing();
              onDone();
            }
          }}
        />
      </form>
    );
  }

  const parts = path === null ? [] : split(path);
  // Bagian pertama `/` sudah tampak sebagai pemisah.
  const gapFrom = parts[0]?.name === "/" ? 2 : 1;
  return (
    <div
      ref={bar}
      className="field file-path file-crumbs"
      role="navigation"
      aria-label={t.files.path}
      aria-disabled={disabled || undefined}
      data-tip={path === null ? undefined : t.files.pathTip}
      onDoubleClick={startEditing}
    >
      {parts.length === 0 && <span className="muted">{t.files.path}</span>}
      {parts.map(({ name, path: target }, index) => (
        <span key={target} className="file-crumb">
          {index >= gapFrom && <span className="file-crumb-gap" aria-hidden="true">›</span>}
          <button
            type="button"
            disabled={disabled}
            aria-current={index === parts.length - 1 ? "location" : undefined}
            data-tip={printable(target)}
            onClick={(event) => {
              window.clearTimeout(pending.current);
              // Dari keyboard: langsung. Klik kedua dari klik dua kali ditangani `onDoubleClick`.
              if (event.detail === 0) {
                onOpen(target);
              } else if (event.detail === 1) {
                pending.current = window.setTimeout(() => onOpen(target), CLICK_DELAY);
              }
            }}
          >
            {printable(name)}
          </button>
        </span>
      ))}
    </div>
  );
}
