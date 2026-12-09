/**
 * Pencarian di daftar: setiap kata di `query` harus ada di salah satu `fields`, tanpa membedakan huruf besar/kecil.
 * Query kosong cocok dengan semuanya.
 */
export function matchesWords(fields: readonly string[], query: string): boolean {
  const text = fields.join("\n").toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .every((word) => text.includes(word));
}
