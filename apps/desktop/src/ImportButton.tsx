import { useEffect, useRef, useState } from "react";
import { closeOnEscape } from "./dialogs";
import { type Messages, useMessages } from "./i18n";
import { Icon, type IconName } from "./icons";

/** `java` = data versi Java di PC ini, `file` = file yang dipilih user. */
export type ImportSource = "file" | "java";

/** Teks tombol dan pilihan sumbernya; untuk host `t.import`, untuk snippet `t.snippets.import`. */
export type ImportTexts = Pick<Messages["import"], "button" | "tip" | "title" | "javaFound" | "options">;

interface Props {
  texts: ImportTexts;
  /** Data versi Java yang bisa diimpor ada di PC ini. */
  javaFound: () => Promise<boolean>;
  onImport: (source: ImportSource) => void;
  onError: (reason: unknown) => void;
}

/**
 * Satu tombol Impor. Data versi Java dicari saat tombol diklik, supaya hasilnya selalu sesuai isi PC saat itu. Kalau
 * ada, user memilih sumbernya; kalau tidak, pemilih file profil langsung dibuka.
 */
export function ImportButton({ texts: t, javaFound, onImport, onError }: Props) {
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
          texts={t}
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

function ImportChoice({
  texts,
  onAnswer,
}: {
  texts: ImportTexts;
  onAnswer: (source: ImportSource | null) => void;
}) {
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
      onClose={(event) => {
        // React meneruskan close ke dialog induknya, misalnya Kelola host, yang lalu ikut tertutup.
        event.stopPropagation();
        onAnswer(chosen.current);
      }}
    >
      <h1 id="import-choice-title">{texts.title}</h1>
      <p className="muted">{texts.javaFound}</p>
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
              <strong>{texts.options[source].title}</strong>
              <small>{texts.options[source].detail}</small>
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
