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

/** Salinan `event` dengan tombol Alt dianggap tidak ditekan. */
export function withoutAlt(event: MouseEvent): MouseEvent {
  return new MouseEvent(event.type, {
    bubbles: event.bubbles,
    cancelable: event.cancelable,
    composed: event.composed,
    view: event.view,
    detail: event.detail,
    screenX: event.screenX,
    screenY: event.screenY,
    clientX: event.clientX,
    clientY: event.clientY,
    ctrlKey: event.ctrlKey,
    shiftKey: event.shiftKey,
    metaKey: event.metaKey,
    altKey: false,
    button: event.button,
    buttons: event.buttons,
    relatedTarget: event.relatedTarget,
  });
}

/**
 * Di xterm.js, Alt+drag memilih kolom (kotak) dan tidak bisa dimatikan lewat opsi. TermUL Java tidak punya mode ini, dan
 * Alt sering ditekan untuk shortcut seperti Alt+F4. Klik yang memakai Alt diganti klik yang sama tanpa Alt, jadi drag
 * sesudahnya memilih baris biasa. Kursor `+`-nya dimatikan di CSS.
 *
 * @returns fungsi untuk melepas pemasangannya
 */
export function ignoreAltSelect(element: HTMLElement): () => void {
  const onDown = (event: MouseEvent) => {
    if (!event.altKey || !event.target) {
      return;
    }
    event.stopImmediatePropagation();
    event.target.dispatchEvent(withoutAlt(event));
  };
  element.addEventListener("mousedown", onDown, { capture: true });
  return () => element.removeEventListener("mousedown", onDown, { capture: true });
}

interface CopyPaste {
  copy: (text: string) => void;
  paste: () => void;
}

/**
 * Klik kanan gaya Windows, seperti versi Java: ada teks terpilih berarti salin lalu seleksinya dihapus, tidak ada berarti
 * tempel. Shift+klik kanan dan program di server yang memakai mouse (htop, mc) tetap menerima klik kanan seperti biasa.
 *
 * @returns fungsi untuk melepas pemasangannya
 */
export function rightClickCopyPaste(term: Terminal, element: HTMLElement, actions: CopyPaste): () => void {
  const onDown = (event: MouseEvent) => {
    if (event.button !== 2 || event.shiftKey || term.modes.mouseTrackingMode !== "none") {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    term.focus();
    if (term.hasSelection()) {
      actions.copy(term.getSelection());
      term.clearSelection();
    } else {
      actions.paste();
    }
  };
  element.addEventListener("mousedown", onDown, { capture: true });
  return () => element.removeEventListener("mousedown", onDown, { capture: true });
}
