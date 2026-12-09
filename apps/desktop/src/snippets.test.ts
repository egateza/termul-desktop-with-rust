import { describe, expect, it } from "vitest";
import { CLICK_SLOP, DRAG_THRESHOLD, isDrag, matchesSnippet, nearestCorner, snippetSections, variableNames } from "./snippets";

const labels = { favorites: "Favorit", uncategorized: "Tanpa kategori" };

function item(title: string, category = "", favorite = false) {
  return { title, command: `echo ${title}`, category, favorite };
}

describe("snippet", () => {
  it("nama variabel urut kemunculan tanpa duplikat", () => {
    expect(variableNames("journalctl -u ${service} -n ${lines} # ${service} $HOME ${9x}")).toEqual([
      "service",
      "lines",
    ]);
  });

  it("dicari dari judul atau perintah", () => {
    expect(matchesSnippet({ title: "Reload", command: "sudo systemctl reload nginx" }, "NGINX")).toBe(true);
    expect(matchesSnippet({ title: "Reload", command: "x" }, "  ")).toBe(true);
    expect(matchesSnippet({ title: "Reload", command: "x" }, "disk")).toBe(false);
  });

  it("dikelompokkan: favorit, kategori sesuai urutan, lalu tanpa kategori", () => {
    const categories = [
      { id: "nginx", name: "Nginx" },
      { id: "kosong", name: "Kosong" },
      { id: "db", name: "Database" },
    ];
    const snippets = [
      item("a", "db"),
      item("b", "nginx", true),
      item("c", "nginx"),
      item("d"),
      item("e", "sudah-dihapus"),
    ];
    const sections = snippetSections(snippets, categories, labels);
    expect(sections.map(({ key, items }) => [key, items.map(({ title }) => title)])).toEqual([
      ["favorites", ["b"]],
      ["nginx", ["c"]],
      ["db", ["a"]],
      ["uncategorized", ["d", "e"]],
    ]);
  });
});

describe("tombol snippet", () => {
  it("geseran kecil tetap klik, geseran di salah satu sumbu menjadi seret", () => {
    expect(isDrag(5, 7, DRAG_THRESHOLD)).toBe(false);
    expect(isDrag(-8, 0, DRAG_THRESHOLD)).toBe(true);
    expect(isDrag(0, 9, DRAG_THRESHOLD)).toBe(true);
    expect(isDrag(20, -20, CLICK_SLOP)).toBe(false);
  });

  it("menempel ke sudut terdekat dari titik tengah tombol", () => {
    const area = { left: 100, top: 50, width: 800, height: 400 };
    expect(nearestCorner(area, { x: 120, y: 60 })).toBe("top-left");
    expect(nearestCorner(area, { x: 880, y: 60 })).toBe("top-right");
    expect(nearestCorner(area, { x: 120, y: 440 })).toBe("bottom-left");
    expect(nearestCorner(area, { x: 700, y: 300 })).toBe("bottom-right");
  });
});
