import { describe, expect, it } from "vitest";
import { cellAt, WORD_SEPARATOR } from "./selection";

/** Kata hasil double-click di kolom `column`, dengan aturan pemisah yang sama seperti xterm.js. */
function wordAt(line: string, column: number): string {
  const separates = (c: string | undefined) => c === undefined || WORD_SEPARATOR.includes(c);
  if (separates(line[column])) {
    return "";
  }
  let start = column;
  let end = column;
  while (!separates(line[start - 1])) {
    start--;
  }
  while (!separates(line[end + 1])) {
    end++;
  }
  return line.slice(start, end + 1);
}

describe("seleksi terminal", () => {
  it("double-click hanya memilih huruf, angka, dan garis bawah", () => {
    const line = "dashboard.pelangi.co.id-le-ssl.conf /etc/nginx/sites_enabled";
    expect(wordAt(line, 12)).toBe("pelangi");
    expect(wordAt(line, 0)).toBe("dashboard");
    expect(wordAt(line, 27)).toBe("ssl");
    expect(wordAt(line, 50)).toBe("sites_enabled");
    expect(wordAt("192.168.10.5:2222", 5)).toBe("168");
  });

  it("semua tanda baca ASCII memisahkan kata, kecuali garis bawah", () => {
    for (let code = 0x21; code < 0x7f; code++) {
      const c = String.fromCharCode(code);
      const word = /[A-Za-z0-9_]/.test(c);
      expect(WORD_SEPARATOR.includes(c), c).toBe(!word);
    }
    expect(WORD_SEPARATOR.includes(" ")).toBe(true);
  });

  it("sel dihitung dari ukuran sel, termasuk tepinya", () => {
    expect(cellAt(0, 0, 8.4, 17)).toEqual([0, 0]);
    expect(cellAt(8.39, 16.9, 8.4, 17)).toEqual([0, 0]);
    expect(cellAt(8.4, 17, 8.4, 17)).toEqual([1, 1]);
    expect(cellAt(70, 40, 8.4, 17)).toEqual([8, 2]);
  });
});
