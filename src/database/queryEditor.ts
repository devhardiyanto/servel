import { queryPreferences } from './queryState'
import { autocompletion, snippet, type Completion, type CompletionContext, type CompletionResult } from '@codemirror/autocomplete'
import { history, historyKeymap } from '@codemirror/commands'
import { bracketMatching, HighlightStyle, syntaxHighlighting, syntaxTree } from '@codemirror/language'
import { tags as t } from '@lezer/highlight'
import { MSSQL, MySQL, PostgreSQL, SQLite, sql, type SQLNamespace } from '@codemirror/lang-sql'
import { EditorView, highlightActiveLine, keymap } from '@codemirror/view'
import { kovaTheme } from '@/editor/theme'
import type { CompletionTable, DbKind, QueryStatement } from './api'

const quote = (name: string, kind: DbKind) => {
  if (/^[a-z_][a-z0-9_]*$/i.test(name) && (kind !== 'postgres' || name === name.toLowerCase())) return name
  if (kind === 'mssql') return `[${name.split(']').join(']]')}]`
  const q = kind === 'mysql' || kind === 'mariadb' ? '`' : '"'
  return q + name.split(q).join(q + q) + q
}

function columns(table: CompletionTable, kind: DbKind) {
  return table.columns.map((c) => ({ label: c.name, apply: quote(c.name, kind), type: 'property', detail: `${table.table.name} · ${c.type}` }))
}

function aliasCompletion(context: CompletionContext, tables: CompletionTable[], kind: DbKind): CompletionResult | null {
  if (/String|Comment/.test(syntaxTree(context.state).resolveInner(context.pos, -1).name)) return null
  const match = context.matchBefore(/\b([\w$]+)\.[\w$]*$/)
  if (!match) return null
  const [alias] = match.text.split('.')
  const statement = syntaxTree(context.state).resolveInner(context.pos, -1)
  let node = statement
  while (node.parent && node.name !== 'Statement') node = node.parent
  const source = context.state.sliceDoc(node.from, node.to)
  const relations = source.matchAll(/\b(?:FROM|JOIN|UPDATE)\s+(?:([\w$]+)\.)?([\w$]+)\s+(?:AS\s+)?([\w$]+)/gi)
  for (const [, schema, table, candidate] of relations) {
    if (candidate.toLowerCase() !== alias.toLowerCase()) continue
    const found = tables.find((t) => t.table.name.toLowerCase() === table.toLowerCase() &&
      (!schema || t.table.schema?.toLowerCase() === schema.toLowerCase()))
    if (found) return { from: match.from + alias.length + 1, options: columns(found, kind), validFor: /^[\w$]*$/ }
  }
  return null
}

export function queryLanguage(kind: DbKind, tables: CompletionTable[]) {
  const dialect = kind === 'postgres' ? PostgreSQL : kind === 'sqlite' ? SQLite : kind === 'mssql' ? MSSQL : MySQL
  const schema: Record<string, SQLNamespace> = Object.create(null)
  const schemas = new Map<string, Record<string, SQLNamespace>>()
  for (const table of tables) {
    const options = columns(table, kind)
    schema[table.table.name] ??= options
    if (table.table.schema) {
      let group = schemas.get(table.table.schema)
      if (!group) { group = Object.create(null) as Record<string, SQLNamespace>; schemas.set(table.table.schema, group) }
      group[table.table.name] = options
    }
  }
  for (const [name, namespace] of schemas) schema[name] = namespace
  return [
    sql({ dialect, schema, upperCaseKeywords: true }),
    dialect.language.data.of({ autocomplete: (ctx: CompletionContext) => aliasCompletion(ctx, tables, kind) }),
    dialect.language.data.of({ autocomplete: snippetSource }),
  ]
}

const BADGES: Record<string, string> = { property: 'col', keyword: 'kw', snippet: 'sn', type: 'tbl', class: 'tbl', namespace: 'tbl', function: 'fn' }
function badge(item: Completion): Node {
  const el = document.createElement('span')
  el.className = 'ac-badge'
  el.textContent = BADGES[item.type ?? ''] ?? 'id'
  el.setAttribute('aria-hidden', 'true')
  return el
}

/** Isi snippet di samping daftar (KD-Q2). */
function snippetInfo(body: string): Node {
  const el = document.createElement('div')
  el.className = 'ac-info'
  el.append(Object.assign(document.createElement('pre'), { textContent: body }))
  if (body.includes('${')) el.append(Object.assign(document.createElement('p'), { textContent: 'Tab jumps to the next field' }))
  return el
}

export const queryEditorExtensions = [
  kovaTheme, highlightActiveLine(), history(), bracketMatching(),
  autocompletion({ icons: false, filterStrict: true, addToOptions: [{ render: badge, position: 20 }], optionClass: (item) => `ac-${item.type ?? 'id'}` }), keymap.of(historyKeymap), EditorView.contentAttributes.of({ 'aria-label': 'SQL editor' }),
]

export function statementAt(statements: QueryStatement[], text: string, position: number): QueryStatement | undefined {
  const offset = new TextEncoder().encode(text.slice(0, position)).length
  return statements.find((s) => offset >= s.from && offset < s.to) ??
    statements.find((s) => s.from >= offset) ?? statements[statements.length - 1]
}

export function snippetSource(context: CompletionContext): CompletionResult | null {
  if (/String|Comment/.test(syntaxTree(context.state).resolveInner(context.pos, -1).name)) return null
  const prefix = context.matchBefore(/[\w-]+$/)
  if (!prefix && !context.explicit) return null
  const options = queryPreferences.value.snippets.filter((s) => s.enabled).map((s) => ({
    type: 'snippet', detail: s.name || 'SQL snippet', label: s.prefix, apply: snippet(s.body), info: () => snippetInfo(s.body), boost: 5,
  }))
  return { from: prefix?.from ?? context.pos, options }
}

/** Warna SQL di editor sama dengan SqlCode (KD-Q1), dari token tema. */
export const queryEditorHighlight = syntaxHighlighting(HighlightStyle.define([
  { tag: [t.keyword, t.operatorKeyword, t.modifier, t.typeName], color: 'var(--accent)' },
  { tag: [t.string, t.special(t.string)], color: 'var(--green)' },
  { tag: [t.number, t.bool, t.null], color: 'var(--amber)' },
  { tag: [t.comment, t.lineComment, t.blockComment], color: 'var(--faint)', fontStyle: 'italic' },
  { tag: t.invalid, color: 'var(--red)' },
]))
