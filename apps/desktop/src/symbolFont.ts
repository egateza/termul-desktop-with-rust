import { useEffect, useState } from "react";
import { type Font, listFonts } from "./ipc";

/**
 * Prompt seperti oh-my-posh dan starship memakai ikon Nerd Font di area Private Use Unicode, yang tidak diisi font
 * cadangan Windows, sehingga tampil sebagai kotak. Nerd Font yang terpasang dipakai sebagai cadangan untuk glyph itu,
 * tanpa pengaturan: font terminal tetap dipakai untuk huruf biasa.
 *
 * Urutan pilihan: font khusus simbol, lalu varian Mono (lebar satu sel), lalu Nerd Font lain.
 */
const PREFERENCE: readonly ((name: string) => boolean)[] = [
  (name) => name === "Symbols Nerd Font Mono",
  (name) => name === "Symbols Nerd Font",
  (name) => /Nerd Font Mono$/i.test(name),
  (name) => /Nerd Font$/i.test(name),
];

/** Nerd Font terpasang yang paling cocok sebagai cadangan ikon, atau `null`. */
export function pickSymbolFont(fonts: readonly Font[]): string | null {
  for (const matches of PREFERENCE) {
    const found = fonts.find((font) => matches(font.name));
    if (found) {
      return found.name;
    }
  }
  return null;
}

// Membaca daftar font membuka setiap font, jadi cukup sekali untuk semua tab.
let lookup: Promise<string | null> | null = null;

/** Nerd Font cadangan; `null` selama dicari atau kalau tidak ada. */
export function useSymbolFont(): string | null {
  const [font, setFont] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    lookup ??= listFonts().then(pickSymbolFont, () => null);
    void lookup.then((found) => current && setFont(found));
    return () => {
      current = false;
    };
  }, []);
  return font;
}
