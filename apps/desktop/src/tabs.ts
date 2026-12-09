/**
 * Pindah tab dengan keyboard, seperti versi Java: Ctrl+Tab berputar ke tab berikutnya (dari tab terakhir kembali ke
 * yang pertama), dan Ctrl+1 sampai Ctrl+9 langsung ke tab ke-N kalau ada.
 */

/** Tab sesudah (`step` 1) atau sebelum (`step` -1) tab aktif, atau `null` kalau tidak ada tab lain. */
export function cycledTab(ids: readonly number[], active: number, step: 1 | -1): number | null {
  if (ids.length < 2) {
    return null;
  }
  const index = Math.max(ids.indexOf(active), 0);
  return ids[(index + step + ids.length) % ids.length] ?? null;
}

/** Tab ke-`number` (mulai dari 1), atau `null` kalau tab sebanyak itu belum ada. */
export function numberedTab(ids: readonly number[], number: number): number | null {
  return ids[number - 1] ?? null;
}
