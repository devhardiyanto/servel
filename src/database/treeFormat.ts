// Angka di pohon dan ringkasan (OT-08): `~1284` menjadi `~1,284`.
const COUNT = /^(~?)(\d{4,})$/

export function formatDetail(detail: string | null): string {
  if (!detail) return ''
  const m = COUNT.exec(detail)
  return m ? m[1] + Number(m[2]).toLocaleString('en-US') : detail
}
