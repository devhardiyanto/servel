// Angka di pohon dan ringkasan (OT-08): `~1284 rows` menjadi `~1,284`.
const COUNT = /^(~?)(\d+)( rows?)?$/

export function formatDetail(detail: string | null): string {
  if (!detail) return ''
  const m = COUNT.exec(detail)
  return m ? m[1] + Number(m[2]).toLocaleString('en-US') : detail
}

/** Ukuran tabel seperti di KD-O1: `64 KB`, `1.2 MB`. */
export function formatBytes(n: number | null | undefined): string {
  if (n == null) return ''
  if (n < 1024) return `${n} B`
  const units = ['KB', 'MB', 'GB', 'TB']
  let v = n / 1024
  let i = 0
  while (v >= 1024 && i < units.length - 1) { v /= 1024; i++ }
  return `${v >= 10 || Number.isInteger(v) ? Math.round(v) : v.toFixed(1)} ${units[i]}`
}
