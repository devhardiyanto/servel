import { describe, expect, it } from 'vitest'
import type { PlanNode } from './api'
import { planRows, planTarget, planTitle } from './planView'

const node = (operation: string, o: Partial<PlanNode> = {}): PlanNode => ({ operation, relation: null, schema: null, detail: null, readRows: null, actualRows: null,
  estimatedRows: null, cost: null, time: null, timeShare: null, fullScan: false, largeSort: false, children: [], ...o })

describe('explain rows (KD-Q3)', () => {
  it('flattens the tree and says how many rows a scan kept', () => {
    const scan = node('Table scan on invoices', { relation: 'invoices', fullScan: true, actualRows: 1284 })
    const rows = planRows([node('Sort', { largeSort: true, children: [node('Filter', { actualRows: 7, children: [scan] })] })])
    expect(rows.map((r) => [r.depth, r.warning])).toEqual([[0, 'Large sort'], [1, ''], [2, 'Full scan: 1,284 read, 7 kept']])
    expect(planRows([node('Seq Scan', { fullScan: true, actualRows: 7, readRows: 10 })])[0].warning).toBe('Full scan: 10 read, 7 kept')
    expect(planRows([node('Seq Scan', { fullScan: true })])[0].warning).toBe('Full scan')
  })
  it('describes joins and scans the server leaves blank', () => {
    const scan = (relation: string) => node('Seq Scan', { relation, fullScan: true, actualRows: 1284 })
    const rows = planRows([node('Nested loop inner join', { children: [node('Filter', { children: [scan('invoices')] }), scan('customers')] })])
    expect(rows.map((r) => r.detail)).toEqual(['invoices × customers', '', 'full scan, 1,284 rows read', 'full scan, 1,284 rows read'])
    expect(planRows([node('Sort', { detail: 'i.due_at · filesort', largeSort: true })])[0].warning).toBe('Using filesort')
  })
  it('names the table once', () => {
    expect(planTitle(node('Seq Scan', { relation: 'invoices' }))).toBe('Seq Scan on invoices')
    expect(planTitle(node('Table scan on invoices', { relation: 'invoices' }))).toBe('Table scan on invoices')
  })
  it('finds the part of the statement a step belongs to', () => {
    const sql = "SELECT * FROM invoices i JOIN customers c ON c.id = i.customer_id WHERE i.status = 'open' ORDER BY i.due_at LIMIT 5;"
    const text = (n: PlanNode) => { const t = planTarget(n, sql); return t && sql.slice(t.from, t.to) }
    expect(text(node('Seq Scan', { relation: 'customers' }))).toBe('customers')
    expect(text(node('Sort'))).toBe('ORDER BY i.due_at')
    expect(text(node('Filter'))).toBe("WHERE i.status = 'open'")
    expect(text(node('Nested Loops'))).toBe('JOIN customers c ON c.id = i.customer_id')
    expect(text(node('Result'))).toBeNull()
  })
})
