/** Jarak tooltip dari elemen dan dari tepi window, dalam px. */
export const TOOLTIP_GAP = 6;

export interface Rect {
  left: number;
  top: number;
  width: number;
  height: number;
}

/**
 * Posisi kiri-atas tooltip: di bawah elemen dan di tengahnya, atau di atasnya kalau di bawah tidak cukup tempat.
 * Selalu digeser supaya tidak keluar dari window.
 */
export function placeTooltip(
  target: Rect,
  tip: { width: number; height: number },
  viewport: { width: number; height: number },
): { left: number; top: number } {
  const below = target.top + target.height + TOOLTIP_GAP;
  const above = target.top - TOOLTIP_GAP - tip.height;
  const fitsBelow = below + tip.height <= viewport.height - TOOLTIP_GAP;
  const top = fitsBelow || above < TOOLTIP_GAP ? below : above;
  const centered = target.left + target.width / 2 - tip.width / 2;
  const maxLeft = viewport.width - TOOLTIP_GAP - tip.width;
  return {
    left: Math.max(TOOLTIP_GAP, Math.min(centered, maxLeft)),
    top: Math.max(TOOLTIP_GAP, Math.min(top, viewport.height - TOOLTIP_GAP - tip.height)),
  };
}
