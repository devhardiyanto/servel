import { describe, expect, it } from 'vitest'
import type { DiagramTable } from './api'
import { columnLabel, diagramKey, edge, keysOnly, layout, relationships, tableWidth } from './schemaDiagram'
import { shortcutError, shortcutKey } from './databaseShortcuts'

const table = (name: string): DiagramTable => ({
  table: { name, database: 'analytics', schema: 'public', kind: 'table' },
  columns: [{ name: 'id', dataType: 'INTEGER', nullable: false, default: null, autoIncrement: false, primaryKey: true, comment: '', editable: true }],
  foreignKeys: [],
})

describe('ER diagram', () => {
  it('connects exact schema and column pairs, layers unlinked tables below, and restores positions', () => {
    const a = table('customers')
    const b = table('invoices')
    const c = table('audit')
    b.foreignKeys.push({ name: 'invoice_customer', columns: ['id'], targetSchema: 'public', targetTable: 'customers',
      targetColumns: ['id'], onDelete: 'RESTRICT', onUpdate: 'NO ACTION', editable: true })
    const links = relationships([a,b,c])
    expect(links).toEqual([{ from: diagramKey(b.table), to: diagramKey(a.table), fromColumn: 0, toColumn: 0, name: 'invoice_customer' }])
    const positions = layout([a,b,c], links, [])
    expect(positions[2].table).toBe(diagramKey(c.table))
    expect(positions[2].y).toBeGreaterThan(positions[0].y)
    expect(layout([a,b,c], links, [{ ...positions[0], x: 300 }])[0].x).toBe(300)
  })

  it('keeps only keys and still links the same columns', () => {
    const a = table('customers')
    const b = table('invoices')
    const text = { ...a.columns[0], name: 'code', primaryKey: false }
    a.columns = [{ ...text, name: 'note' }, a.columns[0], text]
    b.columns = [{ ...text, name: 'status' }, { ...text, name: 'customer_code' }]
    b.foreignKeys.push({ name: 'fk', columns: ['customer_code'], targetSchema: 'public', targetTable: 'customers', targetColumns: ['code'], onDelete: '', onUpdate: '', editable: true })
    const short = keysOnly([a, b])
    expect(short.map((t) => t.columns.map((c) => c.name))).toEqual([['id', 'code'], ['customer_code']])
    expect(relationships(short)[0]).toMatchObject({ fromColumn: 0, toColumn: 1 })
  })

  it('joins boxes on their facing sides', () => {
    const link = { from: 'a', to: 'b', fromColumn: 0, toColumn: 0, name: 'fk' }
    const at = (x: number) => ({ table: '', x, y: 0 })
    expect(edge(link, at(0), at(400))).toMatch(new RegExp(`^M${tableWidth},45 H${(tableWidth + 400) / 2} V45 H400 `))
    expect(edge(link, at(400), at(0))).toMatch(new RegExp(`^M400,45 .* H${tableWidth} `))
    expect(edge(link, at(0), at(10))).toMatch(new RegExp(`^M${tableWidth},45 .* H${tableWidth + 10} `))
  })

  it('fits column text and drops enum values', () => {
    expect(columnLabel('status', "ENUM('open','paid')")).toEqual({ name: 'status', type: 'enum' })
    expect(columnLabel('a_very_long_column_name_here', 'VARCHAR(255)')).toEqual({ name: 'a_very_long_col…', type: 'varchar(255)' })
  })

  it('checks recorded shortcuts against active and reserved keys', () => {
    expect(shortcutError('run','Ctrl+P',{})).toContain('Search everything')
    expect(shortcutError('run','Ctrl+S',{})).toContain('reserved')
    expect(shortcutError('run','Ctrl+Shift+K',{})).toBe('')
    expect(shortcutKey('run',{run:'Ctrl+Shift+K'})).toBe('Ctrl+Shift+K')
  })
})
