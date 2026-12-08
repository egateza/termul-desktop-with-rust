// Salinan dari prototyper termul-icon-pack (packs/shapes.js). Ubah di sana dulu, lalu salin ulang.
// Pembantu untuk menulis isi ikon dengan ringkas. Hasilnya string SVG biasa.
export const p = (d) => `<path d="${d}"/>`;
export const r = (x, y, w, h, rx) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${rx}"/>`;
export const c = (cx, cy, radius) => `<circle cx="${cx}" cy="${cy}" r="${radius}"/>`;

// Titik terisi (bukan garis).
export const dot = (cx, cy, radius = 0.9) => `<circle data-dot cx="${cx}" cy="${cy}" r="${radius}"/>`;

// Menandai satu bentuk sebagai bagian aksen (warna kedua).
export const accent = (shape) => shape.replace(/^<(\w+)/, '<$1 data-accent');
