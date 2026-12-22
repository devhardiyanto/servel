// Baris Explain (KD-Q3): pohon diratakan, label peringatan, dan bagian SQL
// yang terkait dengan satu langkah.
import type { PlanNode } from './api'

export interface PlanRow { node: PlanNode; depth: number; warning: string; detail: string }

const count = (n: number) => n.toLocaleString('en-US', { maximumFractionDigits: 0 })

function warning(node: PlanNode, parent: PlanNode | null): string {
  if (node.largeSort) return /filesort/i.test(`${node.operation} ${node.detail}`) ? 'Using filesort' : 'Large sort'
  if (!node.fullScan) return ''
  // MySQL menaruh penyaringan di langkah induk; mesin lain melaporkannya di scan.
  const read = node.readRows ?? node.actualRows
  const kept = node.readRows !== null ? node.actualRows : parent?.operation === 'Filter' ? parent.actualRows : null
  if (read === null) return 'Full scan'
  return kept === null || kept === read ? `Full scan: ${count(read)} read` : `Full scan: ${count(read)} read, ${count(kept)} kept`
}

const relations = (nodes: PlanNode[]): string[] => nodes.flatMap((n) => (n.relation ? [n.relation] : relations(n.children)))

function detail(node: PlanNode): string {
  if (node.detail) return node.detail
  const read = node.readRows ?? node.actualRows
  if (node.fullScan) return read === null ? 'full scan' : `full scan, ${count(read)} rows read`
  return /join|nested loop|hash match/i.test(node.operation) ? relations(node.children).join(' × ') : ''
}

export function planRows(nodes: PlanNode[], depth = 0, parent: PlanNode | null = null): PlanRow[] {
  return nodes.flatMap((node) => [{ node, depth, warning: warning(node, parent), detail: detail(node) }, ...planRows(node.children, depth + 1, node)])
}

export function planTitle(node: PlanNode): string {
  return node.relation && !node.operation.toLowerCase().includes(node.relation.toLowerCase()) ? `${node.operation} on ${node.relation}` : node.operation
}

const CLAUSES: [RegExp, RegExp][] = [
  [/sort|filesort|order/i, /\bORDER\s+BY\b[^;)]*?(?=\bLIMIT\b|\bOFFSET\b|;|$)/i],
  [/aggregate|group/i, /\bGROUP\s+BY\b[^;)]*?(?=\bHAVING\b|\bORDER\b|\bLIMIT\b|;|$)/i],
  [/filter/i, /\bWHERE\b[^;]*?(?=\bGROUP\s+BY\b|\bORDER\s+BY\b|\bLIMIT\b|;|$)/i],
  [/join|nested loop|hash match|merge/i, /\bJOIN\b[^;]*?(?=\b(?:LEFT|RIGHT|INNER|CROSS|WHERE|GROUP|ORDER|LIMIT)\b|;|$)/i],
]

/** Rentang di SQL yang terkait dengan langkah ini, atau null. */
export function planTarget(node: PlanNode, sql: string): { from: number; to: number } | null {
  const pattern = node.relation
    ? new RegExp(`(?<![\\w$])${node.relation.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\w$])`, 'i')
    : CLAUSES.find(([operation]) => operation.test(node.operation))?.[1]
  const match = pattern?.exec(sql)
  return match ? { from: match.index, to: match.index + match[0].trimEnd().length } : null
}
