import type { SchemaChanges, SchemaEdit } from './api'

export interface Draft<T> { key: number; before: T | null; value: T; deleted: boolean }
let nextId = 0

export function draft<T>(value: T, existing = false): Draft<T> {
  return { key: ++nextId, before: existing ? value : null, value: structuredClone(value), deleted: false }
}

export function changeState<T>(row: Draft<T>): 'deleted' | 'added' | 'changed' | '' {
  if (row.deleted) return 'deleted'
  if (!row.before) return 'added'
  return JSON.stringify(row.before) === JSON.stringify(row.value) ? '' : 'changed'
}

export function edits<T extends { name: string }>(rows: Draft<T>[]): SchemaEdit<T>[] {
  return rows.filter((row) => (!row.deleted || row.before) && changeState(row)).map((row) => ({
    original: row.before?.name ?? null, value: row.deleted ? null : row.value,
  }))
}

export function toggleRemoved<T>(rows: Draft<T>[], row: Draft<T>): void {
  if (row.before) row.deleted = !row.deleted
  else rows.splice(rows.indexOf(row), 1)
}

export function columnNames(value: string): string[] {
  return value.split(',').map((s) => s.trim()).filter(Boolean)
}

/** Isian baru yang belum lengkap, supaya belum diminta DDL-nya ke backend. */
export function incomplete(changes: SchemaChanges): string {
  const values = <T,>(list: SchemaEdit<T>[]) => list.flatMap((edit) => (edit.value ? [edit.value] : []))
  if (values(changes.columns).some((c) => !c.name.trim() || !c.dataType.trim())) return 'Give every new column a name and a type to see the DDL.'
  if (values(changes.indexes).some((i) => !i.name.trim() || !i.columns.length)) return 'Give the index a name and at least one column to see the DDL.'
  if (values(changes.foreignKeys).some((f) => !f.name.trim() || !f.columns.length || !f.targetTable.trim() || !f.targetColumns.length)) return 'Fill in the foreign key name, columns and target to see the DDL.'
  return ''
}
