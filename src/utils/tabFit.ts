/**
 * Tab mana yang tampil dalam satu baris selebar `available`. Mengembalikan
 * indeks tab yang tampil (urut), atau null bila semua muat. Sisa ruang
 * menyisakan tempat untuk tombol "More". Tab aktif selalu ikut tampil:
 * tab terakhir yang muat dikeluarkan sampai tab aktif mendapat tempat.
 */
export function fitTabs(widths: number[], available: number, gap: number, more: number, active: number): number[] | null {
  const total = widths.reduce((a, w) => a + w, 0) + gap * Math.max(0, widths.length - 1)
  if (total <= available) return null
  const room = available - more - gap
  const shown: number[] = []
  let used = 0
  for (let i = 0; i < widths.length; i++) {
    const add = widths[i]! + (shown.length ? gap : 0)
    if (used + add > room) break
    shown.push(i)
    used += add
  }
  if (active >= 0 && !shown.includes(active)) {
    const need = widths[active]! + (shown.length ? gap : 0)
    while (shown.length && used + need > room) {
      const last = shown.pop()!
      used -= widths[last]! + (shown.length ? gap : 0)
    }
    shown.push(active)
    shown.sort((a, b) => a - b)
  }
  return shown
}
