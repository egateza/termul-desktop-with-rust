import { useEffect, useRef, useState } from "react";
import { closeOnEscape } from "./dialogs";
import { formatSize, printable } from "./files";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import { type InstallEvent, installUpdate, openReleasePage, type Release } from "./ipc";
import { type Block, BUNDLED_NOTES, parseNotes, type Span } from "./releaseNotes";

/** Versi yang tampil di "Yang baru". */
const MAX_BUNDLED = 10;

function Text({ spans }: { spans: Span[] }) {
  return spans.map(({ kind, text }, index) => {
    if (kind === "bold") {
      return <strong key={index}>{text}</strong>;
    }
    return kind === "code" ? <code key={index}>{text}</code> : text;
  });
}

function NoteBlock({ block }: { block: Block }) {
  switch (block.kind) {
    case "heading":
      return (
        <h3>
          <Text spans={block.spans} />
        </h3>
      );
    case "paragraph":
      return (
        <p>
          <Text spans={block.spans} />
        </p>
      );
    case "list":
      return (
        <ul>
          {block.items.map((spans, index) => (
            <li key={index}>
              <Text spans={spans} />
            </li>
          ))}
        </ul>
      );
    case "code":
      return <pre>{block.text}</pre>;
  }
}

interface Props {
  /** Versi yang berjalan. */
  version: string;
  /** Rilis yang lebih baru untuk ditawarkan. `null` = "Yang baru", dari catatan yang ikut dibundel. */
  newer: Release[] | null;
  /** Tab yang terbuka dan file yang sedang diedit, yang ikut tertutup saat update dipasang. */
  tabs: number;
  edits: number;
  onError: (reason: unknown) => void;
  onClose: () => void;
}

/**
 * Catatan rilis, untuk update yang tersedia atau versi yang sudah dipakai. Update baru dipasang setelah user menekan
 * Perbarui; tanda tangannya diperiksa Rust.
 */
export function ReleaseDialog({ version, newer, tabs, edits, onError, onClose }: Props) {
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const close = () => dialog.current?.close();
  const [newest] = newer ?? [];
  const releases: (Pick<Release, "version" | "notes"> & Partial<Release>)[] =
    newer ?? BUNDLED_NOTES.slice(0, MAX_BUNDLED);
  const [selected, setSelected] = useState(0);
  const release = releases[selected];
  const blocks = parseNotes(release?.notes ?? "");
  const date = release?.date ? new Date(release.date) : null;
  const notes = useRef<HTMLDivElement>(null);
  const format = new Intl.DateTimeFormat(t.locale, { dateStyle: "long" });
  const [installing, setInstalling] = useState<InstallEvent | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const busy = installing !== null;

  useEffect(() => {
    dialog.current?.showModal();
    // Bawaan browser memfokuskan daftar catatannya, sehingga ring fokusnya langsung tampil.
    dialog.current?.focus();
  }, []);

  useEffect(() => {
    // Dengan kurung: scrollTo bisa mengembalikan Promise, yang akan dipanggil React sebagai cleanup.
    notes.current?.scrollTo(0, 0);
  }, [selected]);

  const install = () => {
    if (!newest) {
      return;
    }
    setProblem(null);
    setInstalling({ kind: "downloading", done: 0, total: null });
    // Kalau berhasil, TermUL ditutup oleh installer; Promise ini hanya selesai kalau gagal.
    installUpdate(newest.version, setInstalling).catch((reason: unknown) => {
      setInstalling(null);
      setProblem(printable(String(reason)));
    });
  };

  const progressText = (event: InstallEvent) =>
    event.kind === "installing"
      ? t.updates.installing
      : event.total === null
        ? t.updates.downloading(formatSize(event.done, t.locale))
        : t.updates.downloadingOf(formatSize(event.done, t.locale), formatSize(event.total, t.locale));

  const openPage = () => {
    // Yang ditawarkan untuk dipasang selalu yang terbaru, walaupun user sedang membaca catatan versi lain.
    openReleasePage(newest?.version ?? release?.version ?? version).catch(onError);
    // Kalau gagal, pesannya tampil di window yang tadinya tertutup dialog ini.
    close();
  };

  return (
    <dialog
      ref={dialog}
      className="modal releases"
      aria-labelledby="releases-title"
      {...closeOnEscape(() => !busy && close())}
      onClose={onClose}
    >
      <h1 id="releases-title">{newest ? t.updates.title(newest.version) : t.updates.whatsNew}</h1>
      {newest && <p className="muted">{t.updates.running(version)}</p>}
      <div className="release-body">
        {releases.length > 1 && (
          <nav aria-label={t.updates.versions}>
            <div className="nav-items">
              {releases.map((item, index) => (
                <button
                  key={item.version}
                  type="button"
                  aria-current={index === selected ? "page" : undefined}
                  onClick={() => setSelected(index)}
                >
                  <span>{item.version}</span>
                  {item.version === version && <small>{t.updates.inUse}</small>}
                </button>
              ))}
            </div>
          </nav>
        )}
        <div ref={notes} className="release-notes" tabIndex={0} role="region" aria-labelledby="release-version">
          <h2 id="release-version">
            {t.updates.heading(release?.version ?? version)}
            {date && !Number.isNaN(date.getTime()) && (
              <span className="muted">{format.format(date)}</span>
            )}
            {release?.test && <span className="muted">{t.updates.test}</span>}
          </h2>
          {blocks.map((block, index) => (
            <NoteBlock key={index} block={block} />
          ))}
          {blocks.length === 0 && <p className="muted">{t.updates.noNotes}</p>}
        </div>
      </div>
      {newest && (tabs > 0 || edits > 0) && !busy && <p className="muted">{t.updates.closesTabs(tabs, edits)}</p>}
      {installing && (
        <div className="update-progress" role="status">
          <span>{progressText(installing)}</span>
          {/* Selalu dengan nilai: tanpa nilai, browser menjalankan animasi terus-menerus. */}
          <progress
            aria-label={progressText(installing)}
            max={installing.kind === "downloading" ? Math.max(installing.total ?? 0, installing.done, 1) : 1}
            value={installing.kind === "downloading" ? installing.done : 1}
          />
        </div>
      )}
      {problem && <p role="alert">{problem}</p>}
      <div className="form-actions">
        <button type="button" className="button cancel" disabled={busy} onClick={close}>
          {newest ? t.updates.later : t.common.close}
        </button>
        <button type="button" className="button" disabled={busy} onClick={openPage}>
          <Icon name="open-external" />
          {t.updates.openPage}
        </button>
        {newest && (
          <button type="button" className="button primary" disabled={busy} onClick={install}>
            <Icon name="download" />
            {t.updates.install}
          </button>
        )}
      </div>
    </dialog>
  );
}
