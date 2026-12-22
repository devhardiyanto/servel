// Kolom Key dan kartu index/foreign key di editor struktur (KD-S1).
import type { DbKind, TableInfo, SchemaColumn, SchemaForeignKey, SchemaIndex } from './api'

export type KeyTag = 'PK' | 'UNI' | 'FK'
export type IndexKind = 'primary' | 'unique' | 'index'

const sameSet = (a: string[], b: string[]) => a.length === b.length && a.every((x) => b.includes(x))

export function indexKind(index: SchemaIndex, primary: string[]): IndexKind {
  if (index.unique && primary.length && (index.name.toUpperCase() === 'PRIMARY' || sameSet(index.columns, primary))) return 'primary'
  return index.unique ? 'unique' : 'index'
}

/** Tag Key per kolom: PK, UNI (index unik satu kolom), FK. */
export function columnKeys(columns: SchemaColumn[], indexes: SchemaIndex[], foreignKeys: SchemaForeignKey[]): Record<string, KeyTag[]> {
  const primary = columns.filter((c) => c.primaryKey).map((c) => c.name)
  const out: Record<string, KeyTag[]> = {}
  for (const c of columns) {
    const tags: KeyTag[] = []
    if (c.primaryKey) tags.push('PK')
    if (indexes.some((i) => i.columns.length === 1 && i.columns[0] === c.name && indexKind(i, primary) === 'unique')) tags.push('UNI')
    if (foreignKeys.some((f) => f.columns.includes(c.name))) tags.push('FK')
    out[c.name] = tags
  }
  return out
}

/** Aksi foreign key yang dikenal server; SQL Server tidak punya RESTRICT. */
export function foreignKeyActions(kind?: DbKind): string[] {
  const all = ['NO ACTION', 'RESTRICT', 'CASCADE', 'SET NULL', 'SET DEFAULT']
  return kind === 'mssql' ? all.filter((a) => a !== 'RESTRICT') : all
}

/** `customer_id → customers.id`. */
export function foreignKeyTarget(f: SchemaForeignKey): string {
  const table = f.targetSchema ? `${f.targetSchema}.${f.targetTable}` : f.targetTable
  return `${f.columns.join(', ')} → ${table}.${f.targetColumns.join(', ')}`
}

/** `InnoDB · utf8mb4_0900_ai_ci · ~1,284 rows`; bagian yang tidak diketahui dilewati. */
export function tableSummary(info: TableInfo): string {
  const rows = info.rows === null ? null : `~${info.rows.toLocaleString('en-US')} ${info.rows === 1 ? 'row' : 'rows'}`
  return [info.engine, info.collation, rows].filter(Boolean).join(' · ')
}
