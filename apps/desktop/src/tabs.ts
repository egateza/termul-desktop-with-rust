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

/** Daftar tab yang panel file-nya terbuka, setelah panel tab `id` dibuka atau ditutup. Tab lain tidak ikut berubah. */
export function toggledTab(ids: readonly number[], id: number): number[] {
  return ids.includes(id) ? ids.filter((other) => other !== id) : [...ids, id];
}

interface Span {
  left: number;
  width: number;
}

/** Posisi sisip untuk titik `x`: sebelum tab pertama yang titik tengahnya di kanan `x`, atau di ujung kanan. */
export function insertionIndex(bounds: readonly Span[], x: number): number {
  const index = bounds.findIndex(({ left, width }) => x < left + width / 2);
  return index < 0 ? bounds.length : index;
}

/**
 * Susunan bilah selama tab ke-`from` diseret sejauh `distance`: posisi sisipnya, dan pergeseran tiap tab. Tab lain
 * bergeser begitu tepi tab yang diseret melewati titik tengahnya. Tab yang diseret tidak keluar dari barisan.
 */
export function dragLayout(
  bounds: readonly Span[],
  from: number,
  distance: number,
): { insertion: number; shifts: number[] } {
  const own = bounds[from];
  const first = bounds[0];
  const last = bounds[bounds.length - 1];
  if (!own || !first || !last) {
    return { insertion: from, shifts: [] };
  }
  const right = (span: Span) => span.left + span.width;
  const moved = Math.max(first.left - own.left, Math.min(distance, right(last) - right(own)));
  const insertion = moved === 0 ? from : insertionIndex(bounds, (moved > 0 ? right(own) : own.left) + moved);
  // Lebar tab beserta jaraknya ke tab sebelah.
  const [previous, next] = [bounds[from - 1], bounds[from + 1]];
  const room = next ? next.left - own.left : previous ? right(own) - right(previous) : 0;
  const shifts = bounds.map((_, index) => {
    if (index === from) {
      return moved;
    }
    return index > from && index < insertion ? -room : index < from && index >= insertion ? room : 0;
  });
  return { insertion, shifts };
}

/** Urutan setelah tab `id` disisipkan di `insertion`. Daftarnya tetap sama kalau tab itu tidak berpindah. */
export function movedTab<T extends { id: number }>(tabs: readonly T[], id: number, insertion: number): readonly T[] {
  const from = tabs.findIndex((tab) => tab.id === id);
  const tab = tabs[from];
  if (!tab || insertion === from || insertion === from + 1) {
    return tabs;
  }
  const others = tabs.filter((other) => other !== tab);
  others.splice(insertion > from ? insertion - 1 : insertion, 0, tab);
  return others;
}
