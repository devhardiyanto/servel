// Open in grid (KD-Q1): SELECT dari satu tabel dibuka sebagai tab tabel yang
// bisa diedit, dengan WHERE dan ORDER BY yang sama. Query lain (JOIN, GROUP BY,
// UNION, subquery) tidak bisa dipetakan ke grid tabel.
import type { DbKind, Filter, Sort, TableRef } from './api'
import { parseOrderBy, parseWhere } from './filterText'

export interface GridSource { table: TableRef; filters: Filter[]; sorts: Sort[] }

const IDENT = String.raw`(?:[A-Za-z_][\w$]*|\x60[^\x60]+\x60|"[^"]+"|\[[^\]]+\])`
const SELECT = new RegExp(
  String.raw`^SELECT\s+(?:TOP\s+\(?\d+\)?\s+)?[\s\S]+?\s+FROM\s+(${IDENT}(?:\s*\.\s*${IDENT}){0,2})` +
    String.raw`(?:\s+(?:AS\s+)?(${IDENT}))?(?:\s+WHERE\s+([\s\S]+?))?(?:\s+ORDER\s+BY\s+([\s\S]+?))?` +
    String.raw`(?:\s+(?:LIMIT|OFFSET|FETCH)\b[\s\S]*)?$`,
  'i',
)
const BLOCKED = /\b(?:JOIN|UNION|INTERSECT|EXCEPT|GROUP\s+BY|HAVING|DISTINCT|INTO|FOR\s+UPDATE)\b|\(\s*SELECT\b/i
const RESERVED = /^(?:WHERE|ORDER|LIMIT|OFFSET|FETCH|GROUP|JOIN|LEFT|RIGHT|INNER|OUTER|CROSS|UNION)$/i

const unquote = (s: string) => s.replace(/^[\x60"[]|[\x60"\]]$/g, '')

/** Buang komentar di awal dan titik koma di akhir. */
function clean(sql: string): string {
  return sql.replace(/^\s*(?:(?:--[^\n]*|\/\*[\s\S]*?\*\/)\s*)*/, '').replace(/;\s*$/, '').trim()
}

function stripPrefix(column: string, prefixes: string[]): string {
  const hit = prefixes.find((p) => column.toLowerCase().startsWith(p.toLowerCase() + '.'))
  return hit ? column.slice(hit.length + 1) : column
}

/**
 * Tabel, filter, dan urutan dari SELECT satu tabel, atau null bila query tidak
 * bisa dibuka di grid. `database` = database aktif tab query.
 */
export function gridSource(sql: string, kind: DbKind, database: string): GridSource | null {
  if (kind === 'redis' || kind === 'mongodb') return null
  const text = clean(sql)
  if (BLOCKED.test(text) || text.includes(';')) return null
  const m = SELECT.exec(text)
  if (!m) return null
  const [, name, alias, where = '', order = ''] = m
  if (alias && RESERVED.test(alias)) return null
  const parts = name.split(/\s*\.\s*/).map(unquote)
  const tableName = parts[parts.length - 1]
  const prefixes = [tableName, ...(alias ? [unquote(alias)] : [])]
  const filters = parseWhere(where)
  const sorts = parseOrderBy(order)
  if (!filters.ok || !sorts.ok) return null
  const mysql = kind === 'mysql' || kind === 'mariadb'
  const qualifier = parts.length > 1 ? parts[parts.length - 2] : null
  const table: TableRef = {
    name: tableName,
    database: mysql && qualifier ? qualifier : parts.length === 3 ? parts[0] : database,
    schema: mysql || kind === 'sqlite' ? null : qualifier ?? (kind === 'mssql' ? 'dbo' : 'public'),
    kind: 'table',
  }
  return {
    table,
    filters: filters.value.map((f) => ({ ...f, column: stripPrefix(f.column, prefixes) })),
    sorts: sorts.value.map((s) => ({ ...s, column: stripPrefix(s.column, prefixes) })),
  }
}
