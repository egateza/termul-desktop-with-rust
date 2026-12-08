import type { FileDrag } from "./ipc";

type Listener = (drag: FileDrag) => void;

const listeners = new Set<Listener>();

/** Diteruskan langsung ke panel, bukan lewat state App: event ini datang di setiap gerakan mouse. */
export function emitFileDrag(drag: FileDrag): void {
  for (const listener of listeners) {
    listener(drag);
  }
}

export function onFileDrag(listener: Listener): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}
