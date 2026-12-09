// Penampung edit grid (KD-D2): perubahan ditahan di sini sampai Save.
// Baris dikenali lewat nilai primary key, jadi edit tetap utuh saat pindah
// halaman, refresh, atau koneksi putus sebentar.
import type { CellValue, Change, Column } from './api'
import { sameValue } from './cells'

export type Key = Record<string, CellValue>

export interface PendingUpdate { key: Key; values: Record<string, CellValue>; original: Record<string, CellValue> }
export interface PendingInsert { id: number; values: Record<string, CellValue> }

export interface EditBuffer {
  updates: Record<string, PendingUpdate>
  deletes: Record<string, Key>
  inserts: PendingInsert[]
  nextId: number
}

export function emptyBuffer(): EditBuffer {
  return { updates: {}, deletes: {}, inserts: [], nextId: 1 }
}

export function pkColumns(columns: Column[]): Column[] {
  return columns.filter((c) => c.primaryKey)
}

/** Nilai primary key baris, atau null bila tabel tanpa PK. */
export function rowKey(columns: Column[], row: CellValue[]): Key | null {
  const key: Key = {}
  let any = false
  columns.forEach((c, i) => {
    if (c.primaryKey) { key[c.name] = row[i] ?? null; any = true }
  })
  return any ? key : null
}

/** Id stabil untuk key (urutan kolom tidak berpengaruh). */
export function keyId(key: Key): string {
  return JSON.stringify(Object.keys(key).sort().map((k) => [k, key[k]]))
}

/**
 * Ubah satu sel baris yang sudah ada. Nilai yang kembali sama dengan aslinya
 * menghapus perubahan itu, jadi sel tidak tetap kuning.
 */
export function setCell(buf: EditBuffer, columns: Column[], row: CellValue[], column: string, value: CellValue): void {
  const key = rowKey(columns, row)
  if (!key) return
  const id = keyId(key)
  const idx = columns.findIndex((c) => c.name === column)
  if (idx < 0) return
  const original = row[idx] ?? null
  const cur = buf.updates[id]
  if (sameValue(original, value)) {
    if (!cur) return
    delete cur.values[column]
    delete cur.original[column]
    if (!Object.keys(cur.values).length) delete buf.updates[id]
    return
  }
  if (cur) {
    cur.values[column] = value
    if (!(column in cur.original)) cur.original[column] = original
  } else {
    buf.updates[id] = { key, values: { [column]: value }, original: { [column]: original } }
  }
}

/** Nilai yang sedang ditampung untuk sel, atau undefined bila tidak berubah. */
export function pendingValue(buf: EditBuffer, columns: Column[], row: CellValue[], column: string): CellValue | undefined {
  const key = rowKey(columns, row)
  if (!key) return undefined
  const u = buf.updates[keyId(key)]
  return u && column in u.values ? u.values[column] : undefined
}

export function isDeleted(buf: EditBuffer, columns: Column[], row: CellValue[]): boolean {
  const key = rowKey(columns, row)
  return !!key && keyId(key) in buf.deletes
}

/** Tandai atau batalkan hapus. Mengembalikan true bila sekarang ditandai hapus. */
export function toggleDelete(buf: EditBuffer, columns: Column[], row: CellValue[]): boolean {
  const key = rowKey(columns, row)
  if (!key) return false
  const id = keyId(key)
  if (id in buf.deletes) {
    delete buf.deletes[id]
    return false
  }
  buf.deletes[id] = key
  return true
}

export function markDeleted(buf: EditBuffer, columns: Column[], row: CellValue[]): void {
  const key = rowKey(columns, row)
  if (key) buf.deletes[keyId(key)] = key
}

/** Baris baru kosong: kolom yang tidak diisi memakai default database. */
export function addInsert(buf: EditBuffer): PendingInsert {
  const ins: PendingInsert = { id: buf.nextId++, values: {} }
  buf.inserts.push(ins)
  return ins
}

export function setInsertCell(buf: EditBuffer, id: number, column: string, value: CellValue | undefined): void {
  const ins = buf.inserts.find((i) => i.id === id)
  if (!ins) return
  if (value === undefined) delete ins.values[column]
  else ins.values[column] = value
}

export function removeInsert(buf: EditBuffer, id: number): void {
  buf.inserts = buf.inserts.filter((i) => i.id !== id)
}

/** Perubahan untuk backend: insert, update, lalu delete (urutan preview SQL). */
export function toChanges(buf: EditBuffer): Change[] {
  const out: Change[] = []
  for (const ins of buf.inserts) out.push({ op: 'insert', values: { ...ins.values } })
  for (const [id, u] of Object.entries(buf.updates)) {
    if (id in buf.deletes) continue
    out.push({ op: 'update', key: { ...u.key }, values: { ...u.values } })
  }
  for (const key of Object.values(buf.deletes)) out.push({ op: 'delete', key: { ...key } })
  return out
}

export interface Summary { inserts: number; updates: number; deletes: number; total: number }

export function summarize(buf: EditBuffer): Summary {
  const deletes = Object.keys(buf.deletes).length
  const updates = Object.keys(buf.updates).filter((id) => !(id in buf.deletes)).length
  const inserts = buf.inserts.length
  return { inserts, updates, deletes, total: inserts + updates + deletes }
}

const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? '' : 's'}`

/** `1 insert · 2 updates · 1 delete`, tanpa bagian yang nol. */
export function summaryText(s: Summary): string {
  const parts: string[] = []
  if (s.inserts) parts.push(plural(s.inserts, 'insert'))
  if (s.updates) parts.push(plural(s.updates, 'update'))
  if (s.deletes) parts.push(plural(s.deletes, 'delete'))
  return parts.join(' · ')
}

export function changesLabel(n: number): string {
  return plural(n, 'change')
}
