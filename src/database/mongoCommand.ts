// Perintah setara shell untuk kaki MongoDB (KD-R2) dan bentuk jumlah dokumen.
import type { MongoFind, MongoPage } from './api'

const given = (s: string) => {
  const text = s.trim().replace(/\s+/g, ' ')
  return text && text !== '{}' ? text : ''
}

export function mongoCommand(collection: string, q: MongoFind): string {
  const target = /^[A-Za-z_$][\w$]*$/.test(collection) ? `db.${collection}` : `db.getCollection(${JSON.stringify(collection)})`
  const projection = given(q.projection)
  const args = projection ? `${given(q.filter) || '{}'}, ${projection}` : given(q.filter)
  const sort = given(q.sort)
  return `${target}.find(${args})${sort ? `.sort(${sort})` : ''}${q.offset ? `.skip(${q.offset})` : ''}.limit(${q.limit})`
}

/** `1–50 of 1,204`, atau tanpa jumlah bila server tidak menghitungnya. */
export function mongoRange(q: MongoFind, page: MongoPage): string {
  const f = (n: number) => n.toLocaleString('en-US')
  if (!page.documents.length) return '0 documents'
  const range = `${f(q.offset + 1)}–${f(q.offset + page.documents.length)}`
  return page.total === null ? range : `${range} of ${f(page.total)}`
}

/** Nilai Extended JSON sederhana (`$oid`, `$date`, angka) tanpa pembungkusnya. */
export function extendedText(value: unknown): string {
  if (value && typeof value === 'object') {
    const entries = Object.entries(value)
    if (entries.length === 1 && /^\$(oid|date|numberLong|numberInt|numberDouble|numberDecimal)$/.test(entries[0][0])) return extendedText(entries[0][1])
  }
  return typeof value === 'string' ? value : JSON.stringify(value)
}
