import { useEffect, useRef } from "react";
import { useMessages } from "./i18n";
import { pasteLines, pastePreview } from "./paste";

interface Props {
  text: string;
  hostName: string;
  onAnswer: (accepted: boolean) => void;
}

/** Fokus awalnya di Batal, supaya Enter yang terlanjur ditekan tidak menjalankan apa pun. */
export function PasteDialog({ text, hostName, onAnswer }: Props) {
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const lines = pasteLines(text);

  useEffect(() => dialog.current?.showModal(), []);

  const answer = (accepted: boolean) => {
    // Selama dialog terbuka, terminal di belakangnya tidak bisa menerima fokus.
    dialog.current?.close();
    onAnswer(accepted);
  };

  return (
    <dialog ref={dialog} className="modal paste" onCancel={() => answer(false)}>
      <h1>{t.paste.title(hostName)}</h1>
      <p>{t.paste.body(lines.length)}</p>
      <pre>{pastePreview(lines, t.paste.more)}</pre>
      <div className="form-actions">
        <button type="button" className="button cancel" autoFocus onClick={() => answer(false)}>
          {t.common.cancel}
        </button>
        <button type="button" className="button danger" onClick={() => answer(true)}>
          {t.paste.accept}
        </button>
      </div>
    </dialog>
  );
}
