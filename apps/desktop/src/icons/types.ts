/** Bentuk data paket di prototyper termul-icon-pack (lihat packs/README.md di sana). */
export interface IconPackData {
  id: string;
  name: string;
  /** `stroke` = garis yang mengikuti warna teks, `flat` = warna tertanam dari `palette`. */
  mode: "stroke" | "flat";
  grid: number;
  stroke?: number;
  palette?: Record<string, string>;
  groups: { id: string; name: string; icons: { name: string; label: string; body: string }[] }[];
}
