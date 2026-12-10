/** Partikel jejak kursor di workspace kosong (lihat `CursorTrail`). Posisi dalam piksel CSS, waktu dalam milidetik. */
export interface Particle {
  x: number;
  y: number;
  /** Kecepatan dalam piksel per milidetik. */
  vx: number;
  vy: number;
  age: number;
  life: number;
  size: number;
  /** Partikel aksen memakai `--accent`, sisanya `--foreground`. */
  accent: boolean;
}

/** Batas jumlah partikel, supaya gerakan mouse yang cepat tidak membuat daftarnya tumbuh tanpa batas. */
export const MAX_PARTICLES = 160;

/** Partikel baru di titik kursor; makin jauh kursor bergerak, makin banyak partikelnya (paling banyak 4). */
export function spawn(
  particles: readonly Particle[],
  x: number,
  y: number,
  distance: number,
  random: () => number = Math.random,
): Particle[] {
  const count = Math.min(4, 1 + Math.floor(distance / 10));
  const born = Array.from({ length: count }, (): Particle => {
    const angle = random() * Math.PI * 2;
    const speed = 0.01 + random() * 0.03;
    return {
      x: x + (random() - 0.5) * 6,
      y: y + (random() - 0.5) * 6,
      vx: Math.cos(angle) * speed,
      // Sedikit naik, seperti percikan yang melayang.
      vy: Math.sin(angle) * speed - 0.015,
      age: 0,
      life: 500 + random() * 500,
      size: 1.2 + random() * 2.3,
      accent: random() < 0.7,
    };
  });
  return [...particles, ...born].slice(-MAX_PARTICLES);
}

/** Memajukan semua partikel sebanyak `ms`; yang sudah habis umurnya dibuang. */
export function step(particles: readonly Particle[], ms: number): Particle[] {
  const drag = 0.997 ** ms;
  return particles
    .map((particle) => ({
      ...particle,
      x: particle.x + particle.vx * ms,
      y: particle.y + particle.vy * ms,
      vx: particle.vx * drag,
      vy: particle.vy * drag,
      age: particle.age + ms,
    }))
    .filter(({ age, life }) => age < life);
}

/** Sisa umur dari 1 (baru lahir) sampai 0 (habis); dipakai untuk memudarkan dan mengecilkan partikel. */
export const remaining = ({ age, life }: Particle) => Math.max(0, 1 - age / life);
