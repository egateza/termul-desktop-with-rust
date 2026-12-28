import type { PointerEvent as ReactPointerEvent } from "react";

/** Jarak sebelum dianggap menarik, supaya klik biasa tetap klik. */
const THRESHOLD = 6;

interface Point {
  x: number;
  y: number;
}

interface Drag {
  move: (point: Point) => void;
  /** Hanya dipanggil kalau sempat menarik. `null` = dibatalkan. */
  end: (point: Point | null) => void;
}

/**
 * Mengikuti pointer sejak `onPointerDown` sampai dilepas. Memakai pointer event, karena di Windows penanganan file yang
 * dijatuhkan dari Explorer membuat drag & drop HTML di dalam window tidak berjalan.
 */
export function trackDrag(event: ReactPointerEvent, { move, end }: Drag): void {
  if (event.button !== 0) {
    return;
  }
  const start = { x: event.clientX, y: event.clientY };
  let dragging = false;

  const onMove = ({ clientX: x, clientY: y }: PointerEvent) => {
    dragging ||= Math.hypot(x - start.x, y - start.y) >= THRESHOLD;
    if (dragging) {
      move({ x, y });
    }
  };
  const finish = ({ type, clientX: x, clientY: y }: PointerEvent) => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", finish);
    window.removeEventListener("pointercancel", finish);
    if (dragging) {
      end(type === "pointerup" ? { x, y } : null);
    }
  };
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", finish);
  window.addEventListener("pointercancel", finish);
}
