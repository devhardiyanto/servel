import type { DbKind, PlanNode } from './api'

export function indexSuggestion(node: PlanNode, sql: string, kind: DbKind): string | null {
  if (!node.relation || !/^[\w$]+$/.test(node.relation)) return null
  // Use a simple, single-relation predicate. The clipboard suggestion
  // leaves existing indexes and changes to the database up to the user.
  const relation = /\bFROM\s+(?:([\w$]+)\.)?([\w$]+)(?:\s+(?:AS\s+)?((?!WHERE\b)[\w$]+))?\s+WHERE\s+((?:[\w$]+\.)?[\w$]+)\s*(?:=|>=|<=|>|<)\s*(?:[+-]?\d+\b|'(?:''|[^'])*')/i.exec(sql)
  if (!relation || relation[2].toLowerCase() !== node.relation.toLowerCase() || /\b(?:JOIN|UNION)\b/i.test(sql)) return null
  const field = relation[4].split('.')
  if (field.length === 2 && ![relation[2], relation[3]].some((name) => name?.toLowerCase() === field[0].toLowerCase())) return null
  const column = field[field.length - 1]
  const q = kind === 'mysql' || kind === 'mariadb' ? '`' : '"'
  const quote = (value: string) => q + value.split(q).join(q + q) + q
  const schema = node.schema || relation[1]
  const table = schema ? quote(schema) + '.' + quote(node.relation) : quote(node.relation)
  return `CREATE INDEX ${quote(`idx_${node.relation}_${column}`.slice(0, 63))} ON ${table} (${quote(column)});`
}
