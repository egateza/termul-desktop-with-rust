import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import { type LogEntry, logState, openLogFolder } from "./ipc";
import { mergeEntries } from "./log";

interface Props {
  onClose: () => void;
  onError: (reason: unknown) => void;
}

/** File log memakai UTC; di layar waktu lokal. */
const TIME: Intl.DateTimeFormatOptions = {
  day: "2-digit",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
};

function formatTime(format: Intl.DateTimeFormat, time: string): string {
  const date = new Date(time);
  return Number.isNaN(date.getTime()) ? time : format.format(date);
}

export function LogPanel({ onClose, onError }: Props) {
  const t = useMessages();
  const [entries, setEntries] = useState<LogEntry[]>([]);
  const [problemsOnly, setProblemsOnly] = useState(false);
  const [query, setQuery] = useState("");
  const list = useRef<HTMLDivElement>(null);
  const atBottom = useRef(true);

  useEffect(() => {
    let open = true;
    const add = (added: LogEntry[]) => {
      if (open) {
        setEntries((existing) => mergeEntries(existing, added));
      }
    };
    logState((entry) => add([entry])).then(add, onError);
    return () => {
      open = false;
    };
  }, [onError]);

  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const format = new Intl.DateTimeFormat(t.locale, TIME);
  const rows = entries
    .filter(({ level }) => !problemsOnly || level === "WARN" || level === "ERROR")
    .map((entry) => ({ ...entry, local: formatTime(format, entry.time) }))
    .filter(({ level, local, text }) => {
      const line = `${local} ${level} ${text}`.toLowerCase();
      return words.every((word) => line.includes(word));
    });

  // Ikut ke catatan terbaru, kecuali user sedang menggulir ke atas.
  useLayoutEffect(() => {
    if (list.current && atBottom.current) {
      list.current.scrollTop = list.current.scrollHeight;
    }
  });

  return (
    <section className="log-panel" aria-label={t.log.title}>
      <div className="log-tools">
        <h2>{t.log.title}</h2>
        <select
          className="field"
          aria-label={t.log.level}
          value={problemsOnly ? "problems" : "all"}
          onChange={(event) => setProblemsOnly(event.target.value === "problems")}
        >
          <option value="all">{t.log.allLevels}</option>
          <option value="problems">{t.log.problems}</option>
        </select>
        <input
          className="field"
          type="search"
          placeholder={t.log.search}
          aria-label={t.log.search}
          spellCheck={false}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        <button
          type="button"
          className="button log-folder"
          onClick={() => {
            openLogFolder().catch(onError);
          }}
        >
          <Icon name="folder-open" />
          {t.log.openFolder}
        </button>
        <button type="button" className="button" aria-label={t.log.close} onClick={onClose}>
          <Icon name="close" />
        </button>
      </div>
      <div
        ref={list}
        className="log-list"
        tabIndex={0}
        role="log"
        aria-label={t.log.entries}
        onScroll={({ currentTarget: { scrollHeight, scrollTop, clientHeight } }) => {
          atBottom.current = scrollHeight - scrollTop - clientHeight < 8;
        }}
      >
        {rows.map(({ id, level, local, time, text }) => (
          <div key={id} data-level={level}>
            <time dateTime={time}>{local}</time> <span className="log-level">{level}</span> {text}
          </div>
        ))}
        {rows.length === 0 && <p>{entries.length > 0 ? t.log.noMatch : t.log.empty}</p>}
      </div>
    </section>
  );
}
