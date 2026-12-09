import { useEffect, useRef } from "react";
import { closeOnEscape } from "./dialogs";
import { useMessages } from "./i18n";

interface Props {
  title: string;
  body: string;
  /** Teks yang ditampilkan apa adanya di bawah isi, misalnya perintah yang akan dijalankan. */
  detail?: string;
  accept: string;
  onAnswer: (accepted: boolean) => void;
}

/** Fokus awalnya di Batal, supaya Enter yang terlanjur ditekan tidak menghapus apa pun. */
export function ConfirmDialog({ title, body, detail, accept, onAnswer }: Props) {
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const accepted = useRef(false);

  useEffect(() => dialog.current?.showModal(), []);

  // Selalu ditutup lewat close(), supaya fokus kembali ke tempat semula.
  return (
    <dialog
      ref={dialog}
      className="modal confirm"
      {...closeOnEscape(() => dialog.current?.close())}
      onClose={() => onAnswer(accepted.current)}
    >
      <h1>{title}</h1>
      <p>{body}</p>
      {detail !== undefined && <pre className="confirm-detail">{detail}</pre>}
      <div className="form-actions">
        <button
          type="button"
          className="button cancel"
          autoFocus
          onClick={() => dialog.current?.close()}
        >
          {t.common.cancel}
        </button>
        <button
          type="button"
          className="button danger"
          onClick={() => {
            accepted.current = true;
            dialog.current?.close();
          }}
        >
          {accept}
        </button>
      </div>
    </dialog>
  );
}
