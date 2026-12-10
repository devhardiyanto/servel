import type { SchemaEdit } from './api'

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
