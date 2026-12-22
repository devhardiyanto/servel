// Teks layar Schema diff (KD-S3): ringkasan objek dan arah sinkron per baris.
import type { ColumnDifference, KeyDifference, SchemaColumn, SchemaDifference } from './api'

const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? '' : 's'}`

export function objectNote(row: SchemaDifference): string {
  if (row.status === 'added') return 'only in source'
  if (row.status === 'removed') return 'target only'
  if (row.status === 'same') return 'identical'
  const n = row.columns.filter((c) => c.status !== 'same').length + row.keys.length
  return n ? plural(n, 'change') : 'definition'
}

/** Baris yang aman dicentang otomatis: tidak menghapus apa pun di target. */
export function startsChecked(row: SchemaDifference): boolean {
  if (row.blocked || row.status === 'same' || row.status === 'removed') return false
  return ![...row.columns, ...row.keys].some((c) => c.status === 'removed')
}

export function columnText(c: SchemaColumn | null): string {
  if (!c) return 'missing'
  return c.dataType + (c.nullable ? ' NULL' : ' NOT NULL') + (c.default === null ? '' : ` DEFAULT ${c.default}`)
}

export function columnAction(c: ColumnDifference): string {
  if (c.status === 'added') return 'add column'
  if (c.status === 'removed') return 'drop column'
  if (c.status === 'same' || !c.source || !c.target) return c.status
  const { source: a, target: b } = c
  const parts = [
    (c.mappedType ?? a.dataType).toLowerCase() !== b.dataType.toLowerCase() && 'type',
    a.nullable !== b.nullable && 'null',
    a.default !== b.default && 'default',
    a.autoIncrement !== b.autoIncrement && 'auto-increment',
    a.primaryKey !== b.primaryKey && 'primary key',
    a.comment !== b.comment && 'comment',
  ].filter((x): x is string => !!x)
  return `modify ${parts.join(', ') || 'column'}`
}

export function keyAction(k: KeyDifference): string {
  return k.status === 'added' ? 'create' : k.status === 'removed' ? 'drop' : 'recreate'
}

/** Yang berubah lebih dulu; urutan asal dipertahankan di tiap kelompok. */
export function changesFirst<T extends { status: string }>(rows: T[]): T[] {
  return [...rows.filter((r) => r.status !== 'same'), ...rows.filter((r) => r.status === 'same')]
}
