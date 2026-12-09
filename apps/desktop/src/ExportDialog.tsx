import { type ReactNode, useEffect, useRef, useState } from "react";
import { closeOnEscape } from "./dialogs";
import { type Messages, useMessages } from "./i18n";
import { Icon } from "./icons";

type Scope = "all" | "shown" | "picked";

/** Teks dialognya; untuk host `t.export`, untuk snippet `t.snippets.export`. */
export type ExportTexts = Omit<Messages["export"], "button" | "tip">;

export interface ExportItem {
  id: string;
  name: string;
}

interface Props {
  texts: ExportTexts;
  all: ExportItem[];
  /** Yang sedang tampil di daftar, setelah dicari atau dipilih grupnya. */
  shown: ExportItem[];
  /** Yang dipilih di daftar. */
  picked: ExportItem[];
  /** Isi file untuk `ids`. */
  preview: (ids: string[]) => Promise<string>;
  /** Menyimpan lewat dialog "Simpan sebagai" OS; path-nya, atau `null` kalau dibatalkan. */
  save: (ids: string[]) => Promise<string | null>;
  /** Pilihan tambahan di bawah cakupan. */
  options?: ReactNode;
  /** Berubah setiap pilihan tambahan berubah, supaya isi file dibuat ulang. */
  optionsKey?: string;
  onNotify: (text: string) => void;
  onError: (reason: unknown) => void;
  onClose: () => void;
}

/**
 * Ekspor seperti versi Java: pilih cakupan, lihat isinya, lalu salin atau simpan. Isinya tidak berisi secret, jadi boleh
 * lewat webview. Teksnya hanya ditampilkan sebagai teks, tidak pernah sebagai HTML.
 */
export function ExportDialog(props: Props) {
  const { texts, all, shown, picked, preview, save, onNotify, onError } = props;
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const choices: { scope: Scope; label: string; items: ExportItem[] }[] = [
    { scope: "all", label: texts.all, items: all },
    { scope: "shown", label: texts.shown, items: shown },
  ];
  const [first] = picked;
  if (picked.length > 1) {
    choices.push({ scope: "picked", label: texts.picked, items: picked });
  } else if (first) {
    choices.push({ scope: "picked", label: first.name, items: picked });
  }
  const [scope, setScope] = useState<Scope>(picked.length > 1 ? "picked" : "all");
  const chosen = choices.find((choice) => choice.scope === scope) ?? choices[0];
  const ids = (chosen?.items ?? []).map(({ id }) => id);
  const key = `${ids.join()}|${props.optionsKey ?? ""}`;
  const [content, setContent] = useState<{ key: string; text: string } | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => dialog.current?.showModal(), []);
  useEffect(() => {
    if (ids.length === 0) {
      return;
    }
    let current = true;
    preview(ids).then((text) => current && setContent({ key, text }), onError);
    return () => {
      current = false;
    };
    // `key` mewakili isi `ids` dan pilihan tambahan, yang dibuat ulang setiap render.
  }, [key, onError]);

  const text = content?.key === key ? content.text : null;
  const count = ids.length;
  const close = () => dialog.current?.close();

  const copy = () => {
    if (text === null) {
      return;
    }
    navigator.clipboard.writeText(text).then(() => {
      onNotify(texts.copied(count));
      close();
    }, onError);
  };
  const saveFile = () => {
    setSaving(true);
    save(ids)
      .then((path) => {
        if (path) {
          onNotify(texts.saved(count, path));
          close();
        }
      }, onError)
      .finally(() => setSaving(false));
  };

  return (
    <dialog
      ref={dialog}
      className="modal export"
      aria-labelledby="export-title"
      {...closeOnEscape(close)}
      onClose={props.onClose}
    >
      <h1 id="export-title">{texts.title}</h1>
      <div className="export-scopes" role="radiogroup" aria-label={texts.scope}>
        {choices.map((choice) => (
          <label key={choice.scope} className="export-scope">
            <input
              type="radio"
              name="export-scope"
              value={choice.scope}
              checked={choice.scope === chosen?.scope}
              disabled={choice.items.length === 0}
              onChange={() => setScope(choice.scope)}
            />
            <span>{choice.label}</span>
            <span className="muted">{texts.count(choice.items.length)}</span>
          </label>
        ))}
      </div>
      {props.options}
      <div className="export-preview-head">
        <strong>{texts.preview}</strong>
        <span className="muted">{texts.hint}</span>
      </div>
      <pre className="export-preview" aria-label={texts.preview} tabIndex={0}>
        {text ?? ""}
      </pre>
      <div className="form-actions">
        <button type="button" className="button cancel" onClick={close}>
          {t.common.cancel}
        </button>
        <button type="button" className="button" disabled={text === null} onClick={copy}>
          <Icon name="copy" />
          {texts.copy}
        </button>
        <button
          type="button"
          className="button primary"
          disabled={count === 0 || saving}
          onClick={saveFile}
        >
          <Icon name="export" />
          {texts.save}
        </button>
      </div>
    </dialog>
  );
}
