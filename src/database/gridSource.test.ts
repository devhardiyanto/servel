import { describe, expect, it } from 'vitest'
import { gridSource } from './gridSource'

describe('Open in grid (KD-Q1)', () => {
  it('reads a single-table SELECT with WHERE and ORDER BY', () => {
    const g = gridSource("-- open\nSELECT * FROM invoices WHERE status = 'open' ORDER BY due_at DESC LIMIT 200;", 'mysql', 'acme_shop')
    expect(g?.table).toEqual({ name: 'invoices', database: 'acme_shop', schema: null, kind: 'table' })
    expect(g?.filters).toEqual([{ column: 'status', op: 'eq', value: 'open' }])
    expect(g?.sorts).toEqual([{ column: 'due_at', desc: true }])
  })

  it('drops the alias from columns', () => {
    const g = gridSource('SELECT i.number FROM invoices AS i WHERE i.amount > 10 ORDER BY i.id', 'postgres', 'acme')
    expect(g?.table).toEqual({ name: 'invoices', database: 'acme', schema: 'public', kind: 'table' })
    expect(g?.filters).toEqual([{ column: 'amount', op: 'gt', value: '10' }])
    expect(g?.sorts).toEqual([{ column: 'id', desc: false }])
  })

  it('maps qualified names per dialect', () => {
    expect(gridSource('SELECT * FROM `shop`.`users`', 'mysql', 'other')?.table.database).toBe('shop')
    expect(gridSource('SELECT * FROM billing.accounts', 'postgres', 'acme')?.table.schema).toBe('billing')
    expect(gridSource('SELECT TOP 10 * FROM [sales].[orders]', 'mssql', 'acme')?.table).toEqual({ name: 'orders', database: 'acme', schema: 'sales', kind: 'table' })
    expect(gridSource('SELECT * FROM orders', 'mssql', 'acme')?.table.schema).toBe('dbo')
    expect(gridSource('SELECT * FROM users', 'sqlite', 'main')?.table.schema).toBeNull()
  })

  it('refuses queries the grid cannot show', () => {
    expect(gridSource('SELECT * FROM a JOIN b ON b.id = a.b_id', 'mysql', 'x')).toBeNull()
    expect(gridSource('SELECT status, COUNT(*) FROM invoices GROUP BY status', 'mysql', 'x')).toBeNull()
    expect(gridSource('SELECT * FROM a WHERE id IN (SELECT id FROM b)', 'mysql', 'x')).toBeNull()
    expect(gridSource("SELECT * FROM a WHERE x = 1 OR y = 2", 'mysql', 'x')).toBeNull()
    expect(gridSource('UPDATE a SET x = 1', 'mysql', 'x')).toBeNull()
    expect(gridSource('SELECT 1', 'mysql', 'x')).toBeNull()
    expect(gridSource('SELECT * FROM a', 'redis', 'x')).toBeNull()
  })
})
