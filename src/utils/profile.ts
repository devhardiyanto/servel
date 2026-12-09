// Profile request (N-E): tipe hasil dari src-tauri/src/profile/mod.rs dan
// fungsi murni untuk tabel fungsi dan flame graph.

export interface ProfileFunc {
  name: string
  calls: number
  /** Mikrodetik. */
  incl: number
  excl: number
  file: string | null
  line: number | null
  /** File milik project (bukan vendor/). */
  own: boolean
}

export interface FlameRect {
  /** Indeks ke `names`. */
  n: number
  d: number
  /** Awal dan lebar dalam mikrodetik. */
  x: number
  w: number
}

export interface Profile {
  id: string
  method: string
  uri: string
  status: number
  time: number
  ms: number
  total: number
  calls: number
  functions: ProfileFunc[]
  functionCount: number
  names: string[]
  flame: FlameRect[]
  php: string | null
  xhprof: string | null
}

export interface Armed { id: string; path: string; skipAssets: boolean; expires: number }
export interface RunSummary { id: string; method: string; uri: string; time: number; ms: number }

export interface ProfileStatus {
  php: boolean
  unsupported: string | null
  phpVersion: string | null
  build: string | null
  xhprof: 'loaded' | 'file' | 'missing'
  xhprofVersion: string | null
  canInstall: boolean
  on: boolean
  active: boolean
  armed: Armed | null
  timedOut: string | null
  runs: RunSummary[]
  error: string | null
}

/** Mikrodetik ke teks: `690 ms`, `1.2 s`, `0.4 ms`. */
export function formatUs(us: number): string {
  if (us >= 1_000_000) return `${(us / 1_000_000).toFixed(us >= 10_000_000 ? 0 : 1)} s`
  if (us >= 10_000) return `${Math.round(us / 1000)} ms`
  if (us >= 1000) return `${(us / 1000).toFixed(1)} ms`
  if (us <= 0) return '0 ms'
  return `${(us / 1000).toFixed(2)} ms`
}

/** Bagian dari total sebagai persen bulat (0 bila total 0). */
export function share(us: number, total: number): number {
  if (total <= 0) return 0
  return Math.max(0, Math.min(100, Math.round((us / total) * 100)))
}

export type SortKey = 'incl' | 'excl' | 'calls' | 'name'

/** Urutkan dan saring tabel fungsi. `own` = hanya fungsi milik project. */
export function sortFunctions(list: ProfileFunc[], key: SortKey, query = '', own = false): ProfileFunc[] {
  const q = query.trim().toLowerCase()
  const out = list.filter((f) => (!own || f.own) && (!q || f.name.toLowerCase().includes(q)))
  out.sort((a, b) => {
    if (key === 'name') return a.name.localeCompare(b.name)
    return b[key] - a[key] || b.incl - a.incl || a.name.localeCompare(b.name)
  })
  return out
}

/** Nama pendek untuk kotak flame graph: bagian setelah namespace terakhir. */
export function shortName(name: string): string {
  const [cls, method] = name.split('::')
  const tail = cls.split('\\').pop() ?? cls
  return method !== undefined ? `${tail}::${method}` : tail
}

/** Kotak flame graph dalam piksel; kotak lebih sempit dari `minPx` dibuang. */
export interface PlacedRect { n: number; d: number; x: number; w: number; name: string }
export function layoutFlame(p: Pick<Profile, 'flame' | 'names' | 'total'>, width: number, minPx = 1): PlacedRect[] {
  const total = p.total || p.flame.find((r) => r.d === 0)?.w || 0
  if (total <= 0 || width <= 0) return []
  const k = width / total
  return p.flame
    .map((r) => ({ n: r.n, d: r.d, x: r.x * k, w: r.w * k, name: p.names[r.n] ?? '?' }))
    .filter((r) => r.w >= minPx)
}

/** Kedalaman maksimum flame graph (untuk tinggi SVG). */
export function flameDepth(rects: { d: number }[]): number {
  return rects.reduce((m, r) => Math.max(m, r.d + 1), 0)
}

/** Path relatif ke folder project, untuk ditampilkan. */
export function relPath(file: string, root: string): string {
  const r = root.replace(/[\\/]+$/, '')
  if (!r) return file
  const sep = file.charAt(r.length)
  return file.toLowerCase().startsWith(r.toLowerCase()) && (sep === '/' || sep === '\\') ? file.slice(r.length + 1) : file
}

/** Sisa waktu armed dalam detik (tidak negatif). */
export function secondsLeft(a: Armed, nowMs: number): number {
  return Math.max(0, Math.round(a.expires - nowMs / 1000))
}
