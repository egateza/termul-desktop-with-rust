/** Grid titik di workspace kosong (lihat `DotGrid`). Posisi dalam piksel CSS, waktu dalam milidetik. */

/** Jarak antartitik. */
export const SPACING = 22;
/** Jangkauan efek lensa di sekitar kursor. */
export const RADIUS = 150;
/** Seberapa jauh titik di dekat kursor terdorong keluar, seperti dilihat lewat kaca pembesar. */
const PUSH = 12;

/** Pusat lensa: mengejar posisi kursor, dan `strength` naik ke 1 selama kursor di dalam area, turun ke 0 saat keluar. */
export interface Lens {
  x: number;
  y: number;
  strength: number;
}

export const NO_LENS: Lens = { x: 0, y: 0, strength: 0 };

/** Titik setelah terkena lensa. `lift` 0 berarti titik biasa, 1 berarti tepat di bawah kursor. */
export interface Dot {
  x: number;
  y: number;
  lift: number;
}

/** Posisi titik di grid yang memenuhi area, dengan sisa ruang dibagi rata di tepinya. */
export function gridPoints(width: number, height: number): { x: number; y: number }[] {
  const columns = Math.floor(width / SPACING);
  const rows = Math.floor(height / SPACING);
  const left = (width - (columns - 1) * SPACING) / 2;
  const top = (height - (rows - 1) * SPACING) / 2;
  const points = [];
  for (let row = 0; row < rows; row++) {
    for (let column = 0; column < columns; column++) {
      points.push({ x: left + column * SPACING, y: top + row * SPACING });
    }
  }
  return points;
}

export function dotAt(x: number, y: number, lens: Lens): Dot {
  const dx = x - lens.x;
  const dy = y - lens.y;
  const distance = Math.hypot(dx, dy);
  if (lens.strength <= 0 || distance >= RADIUS) {
    return { x, y, lift: 0 };
  }
  // Smoothstep, supaya tepi lensa tidak terlihat sebagai garis.
  const near = 1 - distance / RADIUS;
  const lift = near * near * (3 - 2 * near) * lens.strength;
  const push = distance > 0 ? (lift * PUSH) / distance : 0;
  return { x: x + dx * push, y: y + dy * push, lift };
}

/**
 * Memajukan lensa sebanyak `ms` ke arah kursor; `pointer` null berarti kursor di luar area. Hasilnya `settled` kalau
 * lensa sudah diam, supaya animasinya bisa berhenti.
 */
export function follow(
  lens: Lens,
  pointer: { x: number; y: number } | null,
  ms: number,
): { lens: Lens; settled: boolean } {
  const rate = 1 - 0.8 ** (ms / 16);
  const target = pointer ?? lens;
  const next = {
    x: lens.x + (target.x - lens.x) * rate,
    y: lens.y + (target.y - lens.y) * rate,
    strength: lens.strength + ((pointer ? 1 : 0) - lens.strength) * rate,
  };
  const settled =
    Math.hypot(target.x - next.x, target.y - next.y) < 0.3 && Math.abs((pointer ? 1 : 0) - next.strength) < 0.01;
  return settled ? { lens: { ...target, strength: pointer ? 1 : 0 }, settled } : { lens: next, settled };
}
