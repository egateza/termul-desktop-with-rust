import { describe, expect, it } from "vitest";
import { BUNDLED_NOTES, parseNotes } from "./releaseNotes";

const text = (value: string) => ({ kind: "text", text: value });

describe("parseNotes", () => {
  it("membaca judul, paragraf, daftar, dan blok kode", () => {
    const notes = "Satu\r\ndua\n\n## Isi\n- a\n  lanjutan\n- b\n\nTutup\n```powershell\n- bukan daftar\n\n  x\n```";
    expect(parseNotes(notes)).toEqual([
      { kind: "paragraph", spans: [text("Satu dua")] },
      { kind: "heading", spans: [text("Isi")] },
      { kind: "list", items: [[text("a lanjutan")], [text("b")]] },
      { kind: "paragraph", spans: [text("Tutup")] },
      { kind: "code", text: "- bukan daftar\n\n  x" },
    ]);
  });

  it("membaca tebal dan kode, dan hanya mengambil teks link", () => {
    expect(parseNotes("**Baru:** `a*b` di [sini](https://contoh.test/x) ya")).toEqual([
      {
        kind: "paragraph",
        spans: [
          { kind: "bold", text: "Baru:" },
          text(" "),
          { kind: "code", text: "a*b" },
          text(" di sini ya"),
        ],
      },
    ]);
    expect(parseNotes("**Pakai `x` di [y](https://z.test)**")).toEqual([
      { kind: "paragraph", spans: [{ kind: "bold", text: "Pakai x di y" }] },
    ]);
  });

  it("HTML tetap teks biasa, dan blok kode yang tidak ditutup tidak hilang", () => {
    const html = '<img src=x onerror="alert(1)">';
    expect(parseNotes(html)).toEqual([{ kind: "paragraph", spans: [text(html)] }]);
    expect(parseNotes("```\na")).toEqual([{ kind: "code", text: "a" }]);
    expect(parseNotes("")).toEqual([]);
  });
});

it("catatan rilis ikut dibundel dan terbaca", () => {
  expect(BUNDLED_NOTES.map(({ version }) => version)).toContain("0.1.0");
  for (const { notes } of BUNDLED_NOTES) {
    expect(parseNotes(notes).length).toBeGreaterThan(0);
  }
});
