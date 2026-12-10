import type { DiagramPosition, DiagramTable, TableRef } from './api'

export const tableWidth = 210
export const columnHeight = 22
export const headerHeight = 32
export const diagramKey = (table: TableRef) => JSON.stringify([table.schema, table.name])
export const tableHeight = (table: DiagramTable) => headerHeight + Math.max(1, table.columns.length) * columnHeight + 5

export interface Relationship { from: string; to: string; fromColumn: number; toColumn: number; name: string }

export function relationships(tables: DiagramTable[]): Relationship[] {
  const byName = new Map(tables.map((t) => [diagramKey(t.table), t]))
  return tables.flatMap((from) => from.foreignKeys.flatMap((fk) => {
    const key = diagramKey({ ...from.table, name: fk.targetTable, schema: from.table.schema === null ? null : fk.targetSchema ?? from.table.schema })
    const to = byName.get(key)
    if (!to || (from.table.schema === null && fk.targetSchema !== null && fk.targetSchema !== from.table.database)) return []
    return fk.columns.flatMap((name, i) => {
      const a = from.columns.findIndex((c) => c.name === name)
      const b = to.columns.findIndex((c) => c.name === fk.targetColumns[i])
      return a < 0 || b < 0 ? [] : [{ from: diagramKey(from.table), to: key, fromColumn: a, toColumn: b, name: fk.name }]
    })
  }))
}

export function layout(tables: DiagramTable[], links: Relationship[], previous: DiagramPosition[]): DiagramPosition[] {
  const sorted = tables.slice().sort((a, b) => diagramKey(a.table).localeCompare(diagramKey(b.table)))
  const neighbors = new Map(sorted.map((t) => [diagramKey(t.table), new Set<string>()]))
  const lookup = new Map(sorted.map((t) => [diagramKey(t.table), t]))
  const saved = new Map(previous.map((p) => [p.table, p]))
  for (const link of links) {
    neighbors.get(link.from)?.add(link.to)
    neighbors.get(link.to)?.add(link.from)
  }
  const positions: DiagramPosition[] = []
  const remaining = new Set(neighbors.keys())
  let y = 32
  function place(keys: string[]): void {
    for (let i = 0; i < keys.length; i += 3) {
      const row = keys.slice(i, i + 3)
      const height = Math.max(...row.map((key) => tableHeight(lookup.get(key)!)))
      row.forEach((key, col) => positions.push(saved.get(key) ?? { table: key, x: 32 + col * (tableWidth + 88), y }))
      y += height + 46
    }
  }
  const unrelated: string[] = []
  for (const key of remaining) {
    if (!neighbors.get(key)?.size) {
      unrelated.push(key)
      remaining.delete(key)
      continue
    }
    const group = [key]
    remaining.delete(key)
    for (let i = 0; i < group.length; i++) {
      for (const peer of neighbors.get(group[i]) ?? []) if (remaining.delete(peer)) group.push(peer)
    }
    place(group)
  }
  place(unrelated)
  return positions
}

export function edge(link: Relationship, origin: DiagramPosition, dest: DiagramPosition): string {
  const y1 = origin.y + headerHeight + (link.fromColumn + 0.5) * columnHeight
  const y2 = dest.y + headerHeight + (link.toColumn + 0.5) * columnHeight
  const right = origin.x <= dest.x
  const x1 = right ? origin.x + tableWidth : origin.x
  const x2 = right && origin.x !== dest.x ? dest.x : dest.x + tableWidth
  const bend = x1 + (right ? 1 : -1) * Math.max(34, Math.abs(x1 - x2) / 2)
  return `M${x1},${y1} C${bend},${y1} ${bend},${y2} ${x2},${y2}`
}
