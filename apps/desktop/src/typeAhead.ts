import { type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";

/** Milidetik tanpa ketikan sebelum pencarian mulai dari awal lagi. */
export const TYPE_AHEAD_MS = 1000;

/**
 * Nama pertama yang diawali `text`; kalau tidak ada, yang pertama memuatnya. Huruf besar dan kecil sama. `-1` kalau tidak
 * ada.
 */
export function typeAheadMatch(names: readonly string[], text: string): number {
  const wanted = text.toLowerCase();
  if (!wanted) {
    return -1;
  }
  const lower = names.map((name) => name.toLowerCase());
  const start = lower.findIndex((name) => name.startsWith(wanted));
  return start >= 0 ? start : lower.findIndex((name) => name.includes(wanted));
}

/** Tombol ini sebuah huruf yang diketik, bukan shortcut. */
export function isTyping(event: KeyboardEvent): boolean {
  return event.key.length === 1 && !event.ctrlKey && !event.altKey && !event.metaKey;
}

/** Ketikan di sebuah kotak isian bukan untuk daftar file. */
export function inField(event: KeyboardEvent): boolean {
  return event.target instanceof Element && event.target.closest("input, textarea, select, dialog") !== null;
}

/**
 * Mengetik untuk melompat ke sebuah nama di daftar. `text` adalah yang sedang diketik, untuk ditampilkan; kosong lagi
 * setelah [`TYPE_AHEAD_MS`]. `type` mengembalikan `false` kalau ketikannya tidak dipakai, misalnya spasi pertama, supaya
 * tombolnya tetap berfungsi seperti biasa.
 */
export function useTypeAhead(names: readonly string[], onMatch: (index: number) => void) {
  const [text, setText] = useState("");
  const typed = useRef({ text: "", at: 0 });
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  const type = useCallback(
    (key: string, at: number): boolean => {
      const recent = at - typed.current.at < TYPE_AHEAD_MS;
      // Spasi di awal tidak berarti apa-apa.
      const next = (recent ? typed.current.text : "") + key;
      if (!next.trim()) {
        return false;
      }
      typed.current = { text: next, at };
      setText(next);
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setText(""), TYPE_AHEAD_MS);
      const index = typeAheadMatch(names, next);
      if (index >= 0) {
        onMatch(index);
      }
      return true;
    },
    [names, onMatch],
  );
  return { text, type };
}
