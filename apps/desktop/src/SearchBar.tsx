import { useState } from "react";
import { useMessages } from "./i18n";
import { Icon } from "./icons";

interface Props {
  /** `false` kalau tidak ditemukan. */
  onSearch: (text: string, direction: "next" | "previous", typing: boolean) => boolean;
  onClose: () => void;
}

export function SearchBar({ onSearch, onClose }: Props) {
  const t = useMessages();
  const [text, setText] = useState("");
  const [found, setFound] = useState(true);

  const search = (value: string, direction: "next" | "previous", typing = false) =>
    setFound(onSearch(value, direction, typing) || value === "");

  return (
    <form
      className="search-bar"
      onSubmit={(event) => {
        event.preventDefault();
        search(text, "previous");
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          onClose();
        } else if (event.key === "Enter" && event.shiftKey) {
          event.preventDefault();
          search(text, "next");
        }
      }}
    >
      <input
        className="field"
        aria-label={t.terminal.search}
        aria-invalid={!found}
        placeholder={t.terminal.search}
        spellCheck={false}
        autoFocus
        value={text}
        onChange={({ target }) => {
          setText(target.value);
          search(target.value, "previous", true);
        }}
      />
      {!found && <span role="status">{t.terminal.notFound}</span>}
      <button type="submit" className="button" data-tip="Enter" aria-label={t.terminal.previous}>
        <Icon name="chevron-down" className="flip" />
      </button>
      <button
        type="button"
        className="button"
        data-tip="Shift+Enter"
        aria-label={t.terminal.next}
        onClick={() => search(text, "next")}
      >
        <Icon name="chevron-down" />
      </button>
      <button type="button" className="button" aria-label={t.terminal.closeSearch} onClick={onClose}>
        <Icon name="close" />
      </button>
    </form>
  );
}
