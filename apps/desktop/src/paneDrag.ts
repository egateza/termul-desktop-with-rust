import type { PointerEvent as ReactPointerEvent } from "react";

/**
 * Menarik file dari satu panel ke panel lain (PC ke server atau sebaliknya). Memakai pointer event, karena di Windows
 * penanganan file yang dijatuhkan dari Explorer membuat drag & drop HTML di dalam window tidak berjalan.
 */

/** Jarak sebelum dianggap menarik, supaya klik biasa tetap klik. */
const THRESHOLD = 6;

type Drop = (target: string) => void;

/** Panel yang bisa menerima: elemennya diberi atribut `data-pane-drop` berisi id ini. */
export const DROP_ATTRIBUTE = "data-pane-drop";

/**
 * Dipanggil di `onPointerDown` sebuah baris. `drop` dijalankan kalau user melepasnya di panel lain (bukan `source`),
 * dengan id panel itu.
 */
export function startPaneDrag(event: ReactPointerEvent, source: string, label: string, drop: Drop): void {
  if (event.button !== 0) {
    return;
  }
  const start = { x: event.clientX, y: event.clientY };
  let ghost: HTMLDivElement | null = null;
  let over: Element | null = null;

  const targetAt = (x: number, y: number) => {
    const found = document.elementFromPoint(x, y)?.closest(`[${DROP_ATTRIBUTE}]`) ?? null;
    return found?.getAttribute(DROP_ATTRIBUTE) === source ? null : found;
  };
  const move = (moved: PointerEvent) => {
    if (!ghost) {
      if (Math.hypot(moved.clientX - start.x, moved.clientY - start.y) < THRESHOLD) {
        return;
      }
      ghost = document.createElement("div");
      ghost.className = "pane-drag-ghost";
      ghost.textContent = label;
      document.body.append(ghost);
    }
    ghost.style.left = `${moved.clientX + 12}px`;
    ghost.style.top = `${moved.clientY + 12}px`;
    const target = targetAt(moved.clientX, moved.clientY);
    if (target !== over) {
      over?.removeAttribute("data-pane-over");
      target?.setAttribute("data-pane-over", "");
      over = target;
    }
  };
  const finish = (ended: PointerEvent) => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", finish);
    window.removeEventListener("pointercancel", cancel);
    over?.removeAttribute("data-pane-over");
    if (!ghost) {
      return;
    }
    ghost.remove();
    const target = ended.type === "pointerup" ? targetAt(ended.clientX, ended.clientY) : null;
    const id = target?.getAttribute(DROP_ATTRIBUTE);
    if (id) {
      drop(id);
    }
  };
  const cancel = (ended: PointerEvent) => finish(ended);
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", finish);
  window.addEventListener("pointercancel", cancel);
}
