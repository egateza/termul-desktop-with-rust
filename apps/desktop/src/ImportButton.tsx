import { useEffect, useRef, useState } from "react";
import { closeOnEscape } from "./dialogs";
import { useMessages } from "./i18n";
import { Icon, type IconName } from "./icons";
import { javaFound } from "./ipc";

/** `java` = semua data versi Java, `file` = hanya daftar host dari file profil. */
export type ImportSource = "file" | "java";

interface Props {
  onImport: (source: ImportSource) => void;
  onError: (reason: unknown) => void;
}

/**
 * Satu tombol Impor. Data versi Java dicari saat tombol diklik, supaya hasilnya selalu sesuai isi PC saat itu. Kalau
 * ada, user memilih sumbernya; kalau tidak, pemilih file profil langsung dibuka.
 */
export function ImportButton({ onImport, onError }: Props) {
  const t = useMessages().import;
  const [choosing, setChoosing] = useState(false);
  const [checking, setChecking] = useState(false);

  const start = () => {
    setChecking(true);
    javaFound()
      .then((found) => (found ? setChoosing(true) : onImport("file")), onError)
      .finally(() => setChecking(false));
  };

  return (
    <>
      <button
        type="button"
        className="button import"
        data-tip={t.tip}
        disabled={checking}
        onClick={start}
      >
        <Icon name="import" />
        {t.button}
      </button>
      {choosing && (
        <ImportChoice
          onAnswer={(source) => {
            setChoosing(false);
            if (source) {
              onImport(source);
            }
          }}
        />
      )}
    </>
  );
}

const OPTIONS: { source: ImportSource; icon: IconName }[] = [
  { source: "java", icon: "download" },
  { source: "file", icon: "file-text" },
];

function ImportChoice({ onAnswer }: { onAnswer: (source: ImportSource | null) => void }) {
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const chosen = useRef<ImportSource | null>(null);

  useEffect(() => dialog.current?.showModal(), []);

  const choose = (source: ImportSource) => {
    chosen.current = source;
    dialog.current?.close();
  };

  // Selalu ditutup lewat close(), supaya fokus kembali ke tombol Impor.
  return (
    <dialog
      ref={dialog}
      className="modal import-choice"
      aria-labelledby="import-choice-title"
      {...closeOnEscape(() => dialog.current?.close())}
      onClose={() => onAnswer(chosen.current)}
    >
      <h1 id="import-choice-title">{t.import.title}</h1>
      <p className="muted">{t.import.javaFound}</p>
      <div className="import-options">
        {OPTIONS.map(({ source, icon }, index) => (
          <button
            key={source}
            type="button"
            className="import-option"
            data-source={source}
            autoFocus={index === 0}
            onClick={() => choose(source)}
          >
            <Icon name={icon} size={24} />
            <span>
              <strong>{t.import.options[source].title}</strong>
              <small>{t.import.options[source].detail}</small>
            </span>
          </button>
        ))}
      </div>
      <div className="form-actions">
        <button type="button" className="button cancel" onClick={() => dialog.current?.close()}>
          {t.common.cancel}
        </button>
      </div>
    </dialog>
  );
}
