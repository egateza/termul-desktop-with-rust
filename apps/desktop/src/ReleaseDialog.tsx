import { useEffect, useRef, useState } from "react";
import { closeOnEscape } from "./dialogs";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import { openReleasePage, type Release } from "./ipc";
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
  onError: (reason: unknown) => void;
  onClose: () => void;
}

/** Catatan rilis, untuk update yang tersedia atau versi yang sudah dipakai. Memasang update tetap dilakukan user. */
export function ReleaseDialog({ version, newer, onError, onClose }: Props) {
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

  useEffect(() => {
    dialog.current?.showModal();
    // Bawaan browser memfokuskan daftar catatannya, sehingga ring fokusnya langsung tampil.
    dialog.current?.focus();
  }, []);

  useEffect(() => {
    // Dengan kurung: scrollTo bisa mengembalikan Promise, yang akan dipanggil React sebagai cleanup.
    notes.current?.scrollTo(0, 0);
  }, [selected]);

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
      {...closeOnEscape(close)}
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
      <div className="form-actions">
        <button type="button" className="button cancel" onClick={close}>
          {newest ? t.updates.later : t.common.close}
        </button>
        <button type="button" className={newest ? "button primary" : "button"} onClick={openPage}>
          <Icon name="open-external" />
          {t.updates.openPage}
        </button>
      </div>
    </dialog>
  );
}
