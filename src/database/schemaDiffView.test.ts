import { describe, expect, it } from 'vitest'
import type { ColumnDifference, SchemaColumn, SchemaDifference } from './api'
import { changesFirst, columnAction, columnText, keyAction, objectNote, startsChecked } from './schemaDiffView'

const col = (p: Partial<SchemaColumn> = {}): SchemaColumn =>
  ({ name: 'number', dataType: 'VARCHAR(20)', nullable: false, default: null, autoIncrement: false, primaryKey: false, comment: '', editable: true, ...p })
const diff = (p: Partial<ColumnDifference>): ColumnDifference => ({ name: 'number', source: col(), target: col(), mappedType: null, status: 'changed', ...p })
const row = (p: Partial<SchemaDifference>): SchemaDifference =>
  ({ id: 'a', object: { database: 'acme_shop', schema: null, name: 'invoices', kind: 'table' }, status: 'changed', columns: [], details: [], keys: [], blocked: null, ...p })
const dropped = { kind: 'index' as const, name: 'old', source: null, target: '(a)', status: 'removed' as const }

describe('schema diff text', () => {
  it('summarizes each object', () => {
    expect(objectNote(row({ columns: [diff({}), diff({ status: 'same' })], keys: [dropped] }))).toBe('2 changes')
    expect(objectNote(row({ columns: [diff({})] }))).toBe('1 change')
    expect(objectNote(row({}))).toBe('definition')
    expect(objectNote(row({ status: 'removed' }))).toBe('target only')
  })
  it('never checks an object that drops something', () => {
    expect(startsChecked(row({ columns: [diff({})] }))).toBe(true)
    expect(startsChecked(row({ keys: [dropped] }))).toBe(false)
    expect(startsChecked(row({ columns: [diff({ status: 'removed' })] }))).toBe(false)
    expect(startsChecked(row({ status: 'removed' }))).toBe(false)
    expect(startsChecked(row({ status: 'added', blocked: 'manual' }))).toBe(false)
  })
  it('names what changes in a column', () => {
    expect(columnAction(diff({ source: col({ dataType: 'VARCHAR(32)' }) }))).toBe('modify type')
    expect(columnAction(diff({ source: col({ nullable: true, default: "'x'" }) }))).toBe('modify null, default')
    expect(columnAction(diff({ source: col({ dataType: 'DATETIME' }), target: col({ dataType: 'timestamp', nullable: true }), mappedType: 'TIMESTAMP' }))).toBe('modify null')
    expect(columnAction(diff({ status: 'added', target: null }))).toBe('add column')
    expect(columnText(null)).toBe('missing')
    expect(columnText(col({ nullable: true, default: '0' }))).toBe('VARCHAR(20) NULL DEFAULT 0')
    expect(keyAction(dropped)).toBe('drop')
  })
  it('puts differences first', () => {
    expect(changesFirst([{ status: 'same', n: 1 }, { status: 'added', n: 2 }, { status: 'same', n: 3 }]).map((r) => r.n)).toEqual([2, 1, 3])
  })
})
