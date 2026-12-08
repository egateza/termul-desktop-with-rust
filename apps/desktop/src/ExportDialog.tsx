import { useEffect, useRef, useState } from "react";
import { closeOnEscape } from "./dialogs";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import { exportHosts, exportPreview, type Host } from "./ipc";

type Scope = "all" | "shown" | "picked";

interface Props {
  all: Host[];
  /** Host yang sedang tampil di daftar, setelah dicari atau dipilih grupnya. */
  shown: Host[];
  /** Host yang dipilih di daftar. */
  picked: Host[];
  onNotify: (text: string) => void;
  onError: (reason: unknown) => void;
  onClose: () => void;
}

/**
 * Ekspor profil seperti versi Java: pilih cakupan, lihat isinya, lalu salin atau simpan. Isinya tidak berisi secret, jadi
 * boleh lewat webview. Teksnya hanya ditampilkan sebagai teks, tidak pernah sebagai HTML.
 */
export function ExportDialog({ all, shown, picked, onNotify, onError, onClose }: Props) {
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const choices: { scope: Scope; label: string; hosts: Host[] }[] = [
    { scope: "all", label: t.export.all, hosts: all },
    { scope: "shown", label: t.export.shown, hosts: shown },
  ];
  const [first] = picked;
  if (picked.length > 1) {
    choices.push({ scope: "picked", label: t.export.picked, hosts: picked });
  } else if (first) {
    choices.push({ scope: "picked", label: first.name, hosts: picked });
  }
  const [scope, setScope] = useState<Scope>(picked.length > 1 ? "picked" : "all");
  const chosen = choices.find((choice) => choice.scope === scope) ?? choices[0];
  const ids = (chosen?.hosts ?? []).map(({ id }) => id);
  const key = ids.join();
  const [preview, setPreview] = useState<{ key: string; text: string } | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => dialog.current?.showModal(), []);
  useEffect(() => {
    if (ids.length === 0) {
      return;
    }
    let current = true;
    exportPreview(ids).then((text) => current && setPreview({ key, text }), onError);
    return () => {
      current = false;
    };
    // `key` mewakili isi `ids`, yang dibuat ulang setiap render.
  }, [key, onError]);

  const text = preview?.key === key ? preview.text : null;
  const count = ids.length;
  const close = () => dialog.current?.close();

  const copy = () => {
    if (text === null) {
      return;
    }
    navigator.clipboard.writeText(text).then(() => {
      onNotify(t.export.copied(count));
      close();
    }, onError);
  };
  const save = () => {
    setSaving(true);
    exportHosts(ids)
      .then((result) => {
        if (result) {
          onNotify(t.export.saved(result.count, result.path));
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
      onClose={onClose}
    >
      <h1 id="export-title">{t.export.title}</h1>
      <div className="export-scopes" role="radiogroup" aria-label={t.export.scope}>
        {choices.map((choice) => (
          <label key={choice.scope} className="export-scope">
            <input
              type="radio"
              name="export-scope"
              value={choice.scope}
              checked={choice.scope === chosen?.scope}
              disabled={choice.hosts.length === 0}
              onChange={() => setScope(choice.scope)}
            />
            <span>{choice.label}</span>
            <span className="muted">{t.export.count(choice.hosts.length)}</span>
          </label>
        ))}
      </div>
      <div className="export-preview-head">
        <strong>{t.export.preview}</strong>
        <span className="muted">{t.export.hint}</span>
      </div>
      <pre className="export-preview" aria-label={t.export.preview} tabIndex={0}>
        {text ?? ""}
      </pre>
      <div className="form-actions">
        <button type="button" className="button cancel" onClick={close}>
          {t.common.cancel}
        </button>
        <button type="button" className="button" disabled={text === null} onClick={copy}>
          <Icon name="copy" />
          {t.export.copy}
        </button>
        <button
          type="button"
          className="button primary"
          disabled={count === 0 || saving}
          onClick={save}
        >
          <Icon name="export" />
          {t.export.save}
        </button>
      </div>
    </dialog>
  );
}
