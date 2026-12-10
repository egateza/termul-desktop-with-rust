import { expect, test } from "vitest";
import { pickSymbolFont } from "./symbolFont";
import { terminalFontFamily } from "./theme";

const font = (name: string) => ({ name, monospace: true });

test("memilih font simbol, lalu varian Mono, lalu Nerd Font lain", () => {
  const fonts = ["0xProto Nerd Font", "0xProto Nerd Font Mono", "Consolas"].map(font);
  expect(pickSymbolFont(fonts)).toBe("0xProto Nerd Font Mono");
  expect(pickSymbolFont([...fonts, font("Symbols Nerd Font Mono")])).toBe("Symbols Nerd Font Mono");
  expect(pickSymbolFont([font("Hack Nerd Font"), font("Arial")])).toBe("Hack Nerd Font");
});

test("tanpa Nerd Font tidak ada cadangan ikon", () => {
  expect(pickSymbolFont([font("Consolas"), font("Cascadia Mono")])).toBeNull();
});

test("cadangan ikon dipakai setelah font terminal dan font bawaan", () => {
  expect(terminalFontFamily("JetBrains Mono", "0xProto Nerd Font Mono")).toBe(
    '"JetBrains Mono", "Cascadia Mono", "0xProto Nerd Font Mono", Consolas, monospace',
  );
  expect(terminalFontFamily("", "0xProto Nerd Font Mono")).toBe(
    '"Cascadia Mono", "0xProto Nerd Font Mono", Consolas, monospace',
  );
  expect(terminalFontFamily("", null)).toBe('"Cascadia Mono", Consolas, monospace');
});
