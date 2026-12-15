// Filter kolom (seperti panel Columns di DbGate): cari nama kolom, lalu tampil
// atau sembunyikan yang cocok. Hanya tampilan grid; SELECT tetap semua kolom.

/** Kata dipisah koma = salah satu cocok; tanpa koma = substring, tanpa beda huruf besar. */
export function columnMatches(name: string, query: string): boolean {
  const terms = query.split(',').map((t) => t.trim().toLowerCase()).filter(Boolean)
  if (!terms.length) return true
  const n = name.toLowerCase()
  return terms.some((t) => n.includes(t))
}

/**
 * Daftar tersembunyi baru setelah Show/Hide pada kolom yang cocok. Paling
 * sedikit satu kolom tetap tampil supaya grid tidak kosong.
 */
export function applyToMatches(all: string[], hidden: string[], query: string, show: boolean): string[] {
  const matching = all.filter((c) => columnMatches(c, query))
  const next = show
    ? hidden.filter((c) => !matching.includes(c))
    : [...new Set([...hidden, ...matching])]
  if (next.length < all.length) return next.filter((c) => all.includes(c))
  const keep = all.find((c) => !hidden.includes(c)) ?? all[0]
  return next.filter((c) => c !== keep && all.includes(c))
}

/** Kunci penyimpanan pilihan kolom per tabel. */
export function columnStorageKey(connId: string, table: { database: string; schema: string | null; name: string }): string {
  return `kova.db.columns:${connId}:${table.database}.${table.schema ?? ''}.${table.name}`
}
