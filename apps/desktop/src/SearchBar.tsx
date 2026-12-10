import { useEffect, useRef, useState } from "react";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import type { SearchResults } from "./search";

interface Props {
  /** `false` kalau tidak ditemukan. `matchCase` membedakan huruf besar dan kecil. */
  onSearch: (text: string, direction: "next" | "previous", typing: boolean, matchCase: boolean) => boolean;
  onClose: () => void;
  /** Berubah setiap pencarian diminta lagi; kolomnya lalu difokuskan dan isinya dipilih. */
  request: number;
  /** Jumlah hasil dan posisi yang sedang dipilih. */
  results: SearchResults | null;
}

export function SearchBar({ onSearch, onClose, request, results }: Props) {
  const t = useMessages();
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    input.current?.focus();
    input.current?.select();
  }, [request]);
  const [text, setText] = useState("");
  const [found, setFound] = useState(true);
  const [matchCase, setMatchCase] = useState(false);

  const search = (value: string, direction: "next" | "previous", typing = false, exact = matchCase) =>
    setFound(onSearch(value, direction, typing, exact) || value === "");
  /** Hasilnya langsung dihitung ulang, tanpa pindah dari posisi sekarang kalau masih cocok. */
  const toggleCase = () => {
    setMatchCase(!matchCase);
    search(text, "previous", true, !matchCase);
    input.current?.focus();
  };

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
        } else if (event.altKey && event.code === "KeyC") {
          event.preventDefault();
          toggleCase();
        }
      }}
    >
      <input
        className="field"
        aria-label={t.terminal.search}
        aria-invalid={!found}
        placeholder={t.terminal.search}
        ref={input}
        spellCheck={false}
        value={text}
        onChange={({ target }) => {
          setText(target.value);
          search(target.value, "previous", true);
        }}
      />
      {!found ? (
        <span role="status">{t.terminal.notFound}</span>
      ) : (
        text &&
        results &&
        results.count > 0 && (
          <span role="status" className="search-count">
            {results.index < 0
              ? t.terminal.manyMatches(results.count)
              : t.terminal.matches(results.index + 1, results.count)}
          </span>
        )
      )}
      <button
        type="button"
        className="button match-case"
        aria-pressed={matchCase}
        aria-label={t.terminal.matchCase}
        data-tip={`${t.terminal.matchCase} (Alt+C)`}
        onClick={toggleCase}
      >
        Aa
      </button>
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
