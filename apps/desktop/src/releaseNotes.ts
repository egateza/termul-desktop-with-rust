/** Teks di dalam satu baris. Link hanya diambil teksnya. */
export interface Span {
  kind: "text" | "bold" | "code";
  text: string;
}

export type Block =
  | { kind: "heading" | "paragraph"; spans: Span[] }
  | { kind: "list"; items: Span[][] }
  | { kind: "code"; text: string };

const INLINE = /`([^`]+)`|\*\*(.+?)\*\*|\[([^\]]+)\]\([^\s)]+\)/g;

function inline(line: string): Span[] {
  const spans: Span[] = [];
  const add = (kind: Span["kind"], text: string) => {
    const last = spans[spans.length - 1];
    if (last?.kind === "text" && kind === "text") {
      last.text += text;
    } else if (text) {
      spans.push({ kind, text });
    }
  };
  let end = 0;
  for (const match of line.matchAll(INLINE)) {
    const [whole, code, bold, link] = match;
    add("text", line.slice(end, match.index));
    if (code !== undefined) {
      add("code", code);
    } else if (bold !== undefined) {
      add("bold", bold.replace(INLINE, (_, inner, __, label) => inner ?? label));
    } else {
      add("text", link ?? "");
    }
    end = match.index + whole.length;
  }
  add("text", line.slice(end));
  return spans;
}

/**
 * Bagian markdown yang dipakai catatan rilis, seperti versi Java: judul, daftar, paragraf, blok kode, tebal, dan kode.
 * Hasilnya data yang digambar React sebagai teks, tidak pernah HTML. Sintaks lain tampil apa adanya.
 */
export function parseNotes(notes: string): Block[] {
  const blocks: Block[] = [];
  let items: string[] | null = null;
  let text: string[] = [];
  let code: string[] | null = null;
  const flush = () => {
    if (items) {
      blocks.push({ kind: "list", items: items.map(inline) });
    } else if (text.length > 0) {
      blocks.push({ kind: "paragraph", spans: inline(text.join(" ")) });
    }
    items = null;
    text = [];
  };
  const endCode = () => {
    if (code) {
      blocks.push({ kind: "code", text: code.join("\n") });
    }
    code = null;
  };
  for (const raw of notes.split(/\r?\n/)) {
    const line = raw.trim();
    if (line.startsWith("```")) {
      flush();
      if (code) {
        endCode();
      } else {
        code = [];
      }
      continue;
    }
    if (code) {
      (code as string[]).push(raw);
      continue;
    }
    const heading = /^#{1,6}\s+(.*)/.exec(line)?.[1];
    const item = /^[-*]\s+(.*)/.exec(line)?.[1];
    if (heading !== undefined) {
      flush();
      blocks.push({ kind: "heading", spans: inline(heading) });
    } else if (item !== undefined) {
      if (!items) {
        flush();
      }
      items = [...(items ?? []), item];
    } else if (!line) {
      flush();
    } else if (items) {
      // Baris lanjutan dari butir sebelumnya.
      const list: string[] = items;
      items = [...list.slice(0, -1), `${list[list.length - 1]} ${line}`];
    } else {
      text.push(line);
    }
  }
  flush();
  endCode();
  return blocks;
}

const FILES = import.meta.glob<string>("../../../docs/release-notes/v*.md", {
  eager: true,
  query: "?raw",
  import: "default",
});

/** Catatan rilis yang ikut dibundel, terbaru di depan, jadi "Yang baru" bisa dibaca tanpa internet. */
export const BUNDLED_NOTES: { version: string; notes: string }[] = Object.entries(FILES)
  .map(([path, notes]) => ({ version: path.replace(/^.*\/v|\.md$/g, ""), notes }))
  .sort((a, b) => b.version.localeCompare(a.version, "en", { numeric: true }));
