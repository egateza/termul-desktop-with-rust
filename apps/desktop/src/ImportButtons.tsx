import { useMessages } from "./i18n";
import { Icon } from "./icons";

/** `java` = semua data versi Java, `file` = hanya daftar host. */
export type ImportSource = "file" | "java";

interface Props {
  hasJava: boolean;
  onImport: (source: ImportSource) => void;
}

export function ImportButtons({ hasJava, onImport }: Props) {
  const t = useMessages().import;
  return (
    <>
      {hasJava && (
        <button
          type="button"
          className="button import-java"
          data-tip={t.javaTip}
          onClick={() => onImport("java")}
        >
          <Icon name="download" />
          {t.java}
        </button>
      )}
      <button
        type="button"
        className="button import-file"
        data-tip={t.fileTip}
        onClick={() => onImport("file")}
      >
        <Icon name="folder-open" />
        {t.file}
      </button>
    </>
  );
}
