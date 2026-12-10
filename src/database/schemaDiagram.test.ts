import { describe, expect, it } from 'vitest'
import type { DiagramTable } from './api'
import { diagramKey, layout, relationships } from './schemaDiagram'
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

  it('checks recorded shortcuts against active and reserved keys', () => {
    expect(shortcutError('run','Ctrl+P',{})).toContain('Search everything')
    expect(shortcutError('run','Ctrl+S',{})).toContain('reserved')
    expect(shortcutError('run','Ctrl+Shift+K',{})).toBe('')
    expect(shortcutKey('run',{run:'Ctrl+Shift+K'})).toBe('Ctrl+Shift+K')
  })
})
