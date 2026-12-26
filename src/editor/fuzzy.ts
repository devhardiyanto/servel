// Pencocokan Quick Open: huruf query harus muncul berurutan di path.
// Skor lebih tinggi untuk huruf yang cocok di nama file, di awal kata, dan
// berurutan; bila sama, nama yang lebih pendek menang, lalu path yang lebih pendek.

export interface Match { path: string; score: number; hits: number[] }

const SEP = /[\\/_\-. ]/

function wordStart(path: string, i: number): boolean {
  if (i === 0 || SEP.test(path[i - 1])) return true
  return path[i] >= 'A' && path[i] <= 'Z' && path[i - 1] >= 'a' && path[i - 1] <= 'z'
}

/** Cocokkan dengan pilihan huruf bernilai tertinggi, bukan kemunculan pertama. */
export function fuzzy(query: string, path: string): Match | null {
  const q = query.toLowerCase().replace(/\s+/g, '')
  if (!q) return { path, score: 0, hits: [] }
  const p = path.toLowerCase()
  const n = p.length
  let at = -1
  for (const c of q) {
    at = p.indexOf(c, at + 1)
    if (at < 0) return null
  }
  const nameStart = path.lastIndexOf('/') + 1
  const base = new Array<number>(n)
  for (let i = 0; i < n; i++) base[i] = 1 + (i >= nameStart ? 2 : 0) + (wordStart(path, i) ? 3 : 0)
  // prev[i]: skor terbaik bila huruf query sebelumnya jatuh di i.
  let prev = new Array<number>(n).fill(-Infinity)
  const from: Int32Array[] = []
  for (let k = 0; k < q.length; k++) {
    const cur = new Array<number>(n).fill(-Infinity)
    const back = new Int32Array(n).fill(-1)
    let best = k === 0 ? 0 : -Infinity
    let bestAt = -1
    for (let i = 0; i < n; i++) {
      if (p[i] === q[k]) {
        let s = best
        let b = bestAt
        if (i > 0 && prev[i - 1] + 2 > s) { s = prev[i - 1] + 2; b = i - 1 }
        cur[i] = s + base[i]
        back[i] = b
      }
      if (prev[i] > best) { best = prev[i]; bestAt = i }
    }
    from.push(back)
    prev = cur
  }
  let end = 0
  for (let i = 1; i < n; i++) if (prev[i] > prev[end]) end = i
  const hits: number[] = []
  for (let k = q.length - 1, i = end; k >= 0; k--) {
    hits.unshift(i)
    i = from[k][i]
  }
  const name = path.slice(nameStart)
  const dot = name.lastIndexOf('.')
  const stem = dot > 0 ? dot : name.length
  return { path, score: prev[end] - stem * 0.05 - n * 0.001, hits }
}

/** `near`: folder file yang sedang dibuka; hasil di dalamnya didahulukan bila hampir sama. */
export function rank(query: string, paths: string[], limit = 40, near = ''): Match[] {
  const out: Match[] = []
  for (const p of paths) {
    const m = fuzzy(query, p)
    if (!m) continue
    if (near && p.startsWith(near)) m.score += 0.15
    out.push(m)
  }
  out.sort((a, b) => b.score - a.score)
  return out.slice(0, limit)
}
