import type { KeyboardEvent } from "react";

/**
 * Dipasang di dialog yang bisa bertumpuk. Kalau Esc diserahkan ke browser, satu Esc bisa menutup beberapa dialog
 * sekaligus, termasuk form yang belum disimpan. `tabIndex` membuat fokus tetap di dialog saat bagian kosongnya diklik.
 */
export function closeOnEscape(close: () => void) {
  return {
    tabIndex: -1,
    onKeyDown: (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented) {
        event.preventDefault();
        close();
      }
    },
  };
}
