import { CompletionContext, type CompletionSource } from '@codemirror/autocomplete'
import { EditorState } from '@codemirror/state'
import { describe, expect, it } from 'vitest'
import type { CompletionTable, PlanNode } from './api'
import { queryLanguage, snippetSource, statementAt } from './queryEditor'
import { indexSuggestion } from './queryIndex'
import { queryPreferences } from './queryState'

const customers: CompletionTable = {
  table: { name: 'customers', schema: 'public', database: 'analytics', kind: 'table' },
  columns: [{ name: 'email', type: 'text', nullable: false, primaryKey: false, autoIncrement: false, default: null, editable: false }],
}

describe('SQL editor', () => {
  it('finds a statement at a UTF-8 byte offset', () => {
    const sql = "SELECT 'é'; SELECT 2;"
    const statements = [{ sql: "SELECT 'é'", from: 0, to: 12, line: 1 }, { sql: 'SELECT 2', from: 13, to: 22, line: 1 }]
    expect(statementAt(statements, sql, sql.indexOf('2'))?.sql).toBe('SELECT 2')
    expect(statementAt(statements, sql, sql.indexOf('é'))?.sql).toBe("SELECT 'é'")
  })

  it('completes typed columns through a FROM alias', async () => {
    const doc = 'SELECT c. FROM public.customers AS c'
    const state = EditorState.create({ doc, extensions: queryLanguage('postgres', [customers]) })
    const context = new CompletionContext(state, 'SELECT c.'.length, true)
    const sources = state.languageDataAt<CompletionSource>('autocomplete', context.pos)
    const candidates = await Promise.all(sources.map((source) => source(context)))
    expect(candidates.flatMap((entry) => entry?.options ?? [])).toContainEqual(expect.objectContaining({ label: 'email', detail: 'customers · text' }))
  })

  it('only offers snippets that are enabled', () => {
    const previous = queryPreferences.value
    queryPreferences.value = { ...previous, snippets: [
      { prefix: 'sel', name: 'One', body: 'SELECT 1', enabled: true }, { prefix: 'sel2', name: '', body: 'SELECT 2', enabled: false },
    ] }
    try {
      const state = EditorState.create({ doc: 'sel' })
      expect(snippetSource(new CompletionContext(state, 3, false))?.options.map((s) => s.label)).toEqual(['sel'])
    } finally { queryPreferences.value = previous }
  })

  it('suggests an identifier-quoted index only for a matching single table predicate', () => {
    const node: PlanNode = { operation: 'Seq Scan', relation: 'customers', schema: 'public', detail: null, readRows: null, actualRows: null,
      estimatedRows: 50, cost: 18, time: null, timeShare: null, fullScan: true, largeSort: false, children: [] }
    expect(indexSuggestion(node, "SELECT * FROM public.customers c WHERE c.email = 'dev@example.test'", 'postgres'))
      .toBe('CREATE INDEX "idx_customers_email" ON "public"."customers" ("email");')
    expect(indexSuggestion(node, 'SELECT * FROM customers', 'postgres')).toBeNull()
    expect(indexSuggestion({ ...node, schema: 'dbo' }, "SELECT * FROM [customers] WHERE [email] = N'dev@example.test'", 'mssql'))
      .toBe('CREATE INDEX [idx_customers_email] ON [dbo].[customers] ([email]);')
  })
})
