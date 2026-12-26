/** Pesan mentah dari backend menjadi kalimat: huruf awal besar dan diakhiri titik. */
export function sentence(text: string): string {
  const t = text.trim()
  if (!t) return ''
  // Nama file di awal (config.json) ditulis apa adanya.
  const start = /^[\w-]+\.[a-z]+\b/.test(t) ? t[0] : t[0].toUpperCase()
  return `${start}${t.slice(1)}${/[.!?…]$/.test(t) ? '' : '.'}`
}
