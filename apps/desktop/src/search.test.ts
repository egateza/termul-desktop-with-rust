import { expect, test } from "vitest";
import { dispose, findWithoutSelection, markActive, matchesWords, searchDecorations } from "./search";

test("setiap kata harus ada di salah satu kolom, tanpa peduli huruf besar/kecil", () => {
  const fields = ["Buka Pengaturan", "Ctrl+,"];
  expect(matchesWords(fields, "pengaturan")).toBe(true);
  expect(matchesWords(fields, "BUKA ctrl")).toBe(true);
  expect(matchesWords(fields, "  buka   pengaturan ")).toBe(true);
  expect(matchesWords(fields, "buka terminal")).toBe(false);
});

test("query kosong cocok dengan semuanya", () => {
  expect(matchesWords(["apa saja"], "")).toBe(true);
  expect(matchesWords([], "")).toBe(true);
});

test("kata tidak boleh menyeberang antar kolom", () => {
  expect(matchesWords(["Ctrl", "K"], "ctrlk")).toBe(false);
});

test("sorotan pencarian memakai kuning tema, atau cadangan kalau bukan #RRGGBB", () => {
  expect(searchDecorations({ yellow: "#aabbcc", brightYellow: "#ddeeff" })).toMatchObject({
    matchBorder: "#aabbcc",
    activeMatchBorder: "#ddeeff",
  });
  const fallback = searchDecorations({ yellow: "rgba(1,2,3,0.5)", brightYellow: undefined });
  expect(fallback.matchBorder).toMatch(/^#[0-9a-f]{6}$/i);
  expect(fallback.activeMatchColorOverviewRuler).toMatch(/^#[0-9a-f]{6}$/i);
  expect(searchDecorations(undefined).matchOverviewRuler).toMatch(/^#[0-9a-f]{6}$/i);
});

test("latar sorotan adalah kuning tema yang dicampur dengan latar terminal", () => {
  const dark = searchDecorations({ yellow: "#ffff00", brightYellow: "#ffffaa", background: "#000000cc" });
  expect(dark.matchBackground).toBe("#4d4d00");
  expect(dark.activeMatchBackground).toBe("#999900");
  const light = searchDecorations({ yellow: "#ffff00", background: "#ffffff" });
  expect(light.matchBackground).toBe("#ffffb3");
  expect(searchDecorations(undefined).matchBackground).toMatch(/^#[0-9a-f]{6}$/i);
});

/** Terminal palsu: hanya seleksi, dengan lebar 10 kolom. */
function fakeTerminal() {
  let selection: { col: number; row: number; length: number } | null = null;
  const term = {
    cols: 10,
    hasSelection: () => selection !== null,
    select: (col: number, row: number, length: number) => {
      selection = { col, row, length };
    },
    getSelectionPosition: () => {
      if (!selection) return undefined;
      const end = selection.col + selection.length;
      return {
        start: { x: selection.col, y: selection.row },
        end: { x: end % 10, y: selection.row + Math.floor(end / 10) },
      };
    },
    clearSelection: () => {
      selection = null;
    },
  };
  return { term, selected: () => selection };
}

test("hasil pencarian tidak dibiarkan terseleksi, tetapi posisinya menjadi titik mulai berikutnya", () => {
  const { term, selected } = fakeTerminal();
  const first = findWithoutSelection(term, null, () => {
    term.select(8, 3, 5); // Hasil yang terlipat ke baris berikutnya.
    return true;
  });
  expect(selected()).toBeNull();
  expect(first).toEqual({ found: true, cursor: { col: 8, row: 3, length: 5 } });

  let start: unknown;
  findWithoutSelection(term, first.cursor, () => {
    start = selected();
    return false;
  });
  expect(start).toEqual({ col: 8, row: 3, length: 5 });
});

test("seleksi buatan user tetap menjadi titik mulai, dan tidak ditimpa posisi lama", () => {
  const { term, selected } = fakeTerminal();
  term.select(1, 7, 2);
  let start: unknown;
  const result = findWithoutSelection(term, { col: 8, row: 3, length: 5 }, () => {
    start = selected();
    return false;
  });
  expect(start).toEqual({ col: 1, row: 7, length: 2 });
  expect(result).toEqual({ found: false, cursor: null });
});

test("sorotan hasil aktif ada di lapisan atas, satu per baris kalau hasilnya terlipat", () => {
  const markers: number[] = [];
  const disposed: string[] = [];
  const decorations: { x?: number; width?: number; layer?: string; backgroundColor?: string }[] = [];
  const term = {
    cols: 10,
    buffer: { active: { baseY: 100, cursorY: 5 } },
    registerMarker: (offset: number) => {
      markers.push(offset);
      return { dispose: () => disposed.push(`marker ${offset}`) };
    },
    registerDecoration: (options: (typeof decorations)[number]) => {
      decorations.push(options);
      let onDispose = () => {};
      return {
        dispose: () => {
          disposed.push(`decoration ${options.x}`);
          onDispose();
        },
        onRender: () => ({ dispose: () => {} }),
        onDispose: (listener: () => void) => {
          onDispose = listener;
          return { dispose: () => {} };
        },
      };
    },
  } as unknown as Parameters<typeof markActive>[0];
  const marks = markActive(term, { col: 8, row: 103, length: 5 }, { background: "#999900", border: "#ffffaa" });
  expect(markers).toEqual([-2, -1]);
  expect(decorations.map(({ x, width, layer, backgroundColor }) => [x, width, layer, backgroundColor])).toEqual([
    [8, 2, "top", "#999900"],
    [0, 3, "top", "#999900"],
  ]);
  // Decoration dibuang sebelum marker-nya; sebaliknya merusak daftar decoration xterm.
  dispose(marks);
  expect(disposed).toEqual(["decoration 8", "marker -2", "decoration 0", "marker -1"]);
});
