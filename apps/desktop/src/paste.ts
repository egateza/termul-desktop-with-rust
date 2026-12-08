const PREVIEW_LINES = 8;
const PREVIEW_COLUMNS = 120;

/** Di shell, setiap baris baru yang ditempel sama dengan menekan Enter. */
export function runsImmediately(text: string): boolean {
  return /[\r\n]/.test(text);
}

/** Baris kosong di akhir tidak dihitung. */
export function pasteLines(text: string): string[] {
  return text.replace(/[\r\n]+$/, "").split(/\r\n|\r|\n/);
}

export function pastePreview(lines: string[], more: (hidden: number) => string): string {
  const shown = lines
    .slice(0, PREVIEW_LINES)
    .map((line) => (line.length > PREVIEW_COLUMNS ? `${line.slice(0, PREVIEW_COLUMNS)}…` : line));
  const hidden = lines.length - shown.length;
  return [...shown, ...(hidden > 0 ? [more(hidden)] : [])].join("\n");
}
