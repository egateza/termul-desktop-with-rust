import type { MouseEvent } from "react";

/** Untuk `onMouseDown` tombol yang tidak mengambil fokus, supaya user bisa langsung mengetik lagi di terminal. */
export const keepFocus = (event: MouseEvent) => event.preventDefault();
