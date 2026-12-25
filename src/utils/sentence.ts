/** Pesan mentah dari backend menjadi kalimat: huruf awal besar dan diakhiri titik. */
export function sentence(text: string): string {
  const t = text.trim()
  if (!t) return ''
  return `${t[0].toUpperCase()}${t.slice(1)}${/[.!?…]$/.test(t) ? '' : '.'}`
}
