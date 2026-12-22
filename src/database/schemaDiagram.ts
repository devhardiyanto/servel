// Logika ER diagram (KD-S2): relasi dari foreign key, tata letak, dan garis.
import type { DiagramPosition, DiagramTable, TableRef } from './api'

export const tableWidth = 236
export const columnHeight = 24
export const headerHeight = 33
export const diagramKey = (table: TableRef) => JSON.stringify([table.schema, table.name])
export const tableHeight = (table: DiagramTable) => headerHeight + Math.max(1, table.columns.length) * columnHeight + 5

/** Saklar Keys only: kunci primer, kolom FK, dan kolom yang dirujuk FK. */
export function keysOnly(tables: DiagramTable[]): DiagramTable[] {
  const referenced = new Set(tables.flatMap((t) => t.foreignKeys.flatMap((fk) =>
    fk.targetColumns.map((c) => JSON.stringify([fk.targetTable, c])))))
  return tables.map((t) => ({ ...t, columns: t.columns.filter((c) =>
    c.primaryKey || t.foreignKeys.some((fk) => fk.columns.includes(c.name)) || referenced.has(JSON.stringify([t.table.name, c.name]))) }))
}

/** Nama dan tipe yang muat dalam satu baris kotak; sisanya ada di tooltip. */
export function columnLabel(name: string, type: string): { name: string; type: string } {
  const cut = (s: string, n: number) => (s.length > n ? s.slice(0, n - 1) + '…' : s)
  // Isi enum terlalu panjang untuk kotak; tipenya saja cukup di sini.
  const kind = cut(type.toLowerCase().replace(/^(enum|set)\(.*$/, '$1'), 14)
  return { name: cut(name, 28 - kind.length), type: kind }
}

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

/**
 * Garis siku dari kolom FK (banyak, berujung kaki gagak) ke kolom yang
 * dirujuk (satu, berujung garis tegak). Digambar sebagai satu path supaya
 * hasil PNG sama di semua mesin webview.
 */
export function edge(link: Relationship, origin: DiagramPosition, dest: DiagramPosition): string {
  const y1 = origin.y + headerHeight + (link.fromColumn + 0.5) * columnHeight
  const y2 = dest.y + headerHeight + (link.toColumn + 0.5) * columnHeight
  const right = dest.x >= origin.x + tableWidth
  const left = origin.x >= dest.x + tableWidth
  // Kotak yang bertumpuk dihubungkan lewat sisi kanan keduanya.
  const d1 = left ? -1 : 1
  const d2 = right ? -1 : 1
  const x1 = origin.x + (d1 > 0 ? tableWidth : 0)
  const x2 = dest.x + (d2 > 0 ? tableWidth : 0)
  const mid = right || left ? (x1 + x2) / 2 : Math.max(x1, x2) + 28
  return `M${x1},${y1} H${mid} V${y2} H${x2} M${x1},${y1 - 5} L${x1 + 9 * d1},${y1} L${x1},${y1 + 5} M${x2 + 6 * d2},${y2 - 6} V${y2 + 6}`
}
