import type { Terminal } from "@xterm/xterm";

/**
 * Pemisah kata untuk double-click, seperti Windows Terminal dan TermUL Java: kata hanya huruf, angka, dan `_`. Pada
 * `dashboard.pelangi.co.id-le-ssl.conf` hanya `pelangi` yang terpilih saat double-click di sana; drag sesudahnya
 * memperluas per kata.
 */
export const WORD_SEPARATOR = " !\"#$%&'()*+,-./:;<=>?@[\\]^`{|}~";

/** Sel tempat sebuah titik di layar terminal berada. */
export function cellAt(x: number, y: number, width: number, height: number): readonly [number, number] {
  return [Math.floor(x / Math.max(width, 1)), Math.floor(y / Math.max(height, 1))];
}

/**
 * Mouse/touchpad sering bergeser satu-dua pixel saat diklik, dan xterm.js langsung memblok satu karakter. Gerakan
 * yang belum keluar dari sel tempat klik dimulai tidak diteruskan ke xterm.js; begitu pindah sel, xterm.js memilih dari
 * titik klik seperti biasa. Hanya untuk klik kiri biasa tanpa Shift (Shift+klik memperluas seleksi) dan bukan
 * double-click (drag sesudahnya memperluas per kata), dan hanya selama program di server tidak memakai mouse.
 *
 * @returns fungsi untuk melepas pemasangannya
 */
export function ignoreClickJitter(term: Terminal, element: HTMLElement): () => void {
  let start: readonly [number, number] | null = null;
  const cell = (event: MouseEvent) => {
    const screen = element.querySelector(".xterm-screen");
    if (!screen) {
      return null;
    }
    const box = screen.getBoundingClientRect();
    return cellAt(event.clientX - box.left, event.clientY - box.top, box.width / term.cols, box.height / term.rows);
  };
  const onDown = (event: MouseEvent) => {
    const plain = event.button === 0 && event.detail <= 1 && !event.shiftKey && !event.altKey;
    start = plain && term.modes.mouseTrackingMode === "none" ? cell(event) : null;
  };
  const onMove = (event: MouseEvent) => {
    if (!start) {
      return;
    }
    const now = cell(event);
    if (now && now[0] === start[0] && now[1] === start[1]) {
      // Tahap capture di window: xterm.js memasang listener drag-nya di document.
      event.stopPropagation();
    } else {
      start = null;
    }
  };
  const onUp = () => {
    start = null;
  };
  element.addEventListener("mousedown", onDown, { capture: true });
  window.addEventListener("mousemove", onMove, { capture: true });
  window.addEventListener("mouseup", onUp, { capture: true });
  return () => {
    element.removeEventListener("mousedown", onDown, { capture: true });
    window.removeEventListener("mousemove", onMove, { capture: true });
    window.removeEventListener("mouseup", onUp, { capture: true });
  };
}
