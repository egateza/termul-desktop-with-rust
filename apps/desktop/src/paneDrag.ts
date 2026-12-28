import type { PointerEvent as ReactPointerEvent } from "react";
import { trackDrag } from "./pointerDrag";

/** Menarik file dari satu panel ke panel lain (PC ke server atau sebaliknya). */

type Drop = (target: string) => void;

/** Panel yang bisa menerima: elemennya diberi atribut `data-pane-drop` berisi id ini. */
export const DROP_ATTRIBUTE = "data-pane-drop";

/**
 * Dipanggil di `onPointerDown` sebuah baris. `drop` dijalankan kalau user melepasnya di panel lain (bukan `source`),
 * dengan id panel itu.
 */
export function startPaneDrag(event: ReactPointerEvent, source: string, label: string, drop: Drop): void {
  let ghost: HTMLDivElement | null = null;
  let over: Element | null = null;

  const targetAt = (x: number, y: number) => {
    const found = document.elementFromPoint(x, y)?.closest(`[${DROP_ATTRIBUTE}]`) ?? null;
    return found?.getAttribute(DROP_ATTRIBUTE) === source ? null : found;
  };
  trackDrag(event, {
    move: ({ x, y }) => {
      if (!ghost) {
        ghost = document.createElement("div");
        ghost.className = "pane-drag-ghost";
        ghost.textContent = label;
        document.body.append(ghost);
      }
      ghost.style.left = `${x + 12}px`;
      ghost.style.top = `${y + 12}px`;
      const target = targetAt(x, y);
      if (target !== over) {
        over?.removeAttribute("data-pane-over");
        target?.setAttribute("data-pane-over", "");
        over = target;
      }
    },
    end: (point) => {
      over?.removeAttribute("data-pane-over");
      ghost?.remove();
      const id = point && targetAt(point.x, point.y)?.getAttribute(DROP_ATTRIBUTE);
      if (id) {
        drop(id);
      }
    },
  });
}
