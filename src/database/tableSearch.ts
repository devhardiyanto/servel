import { isBoolType, isNumericType } from './cells'

export type SearchCell = { row: number; col: number; name: string; text: string; editable: boolean }
export type Match = SearchCell & { start: number; end: number }
export type Highlight = { text: string; hit?: boolean; current?: boolean }
export type MarkedCells = Map<string, Highlight[]>

export function searchType(type: string): 'text' | 'number' | 'date' | 'skip' {
  if (isBoolType(type) || /^(?:bytea|(?:tiny|medium|long)?blob|(?:var)?binary|geometry\w*|geography|(?:multi)?(?:point|linestring|polygon))\b/i.test(type)) return 'skip'
  if (/^(?:date|datetime|timestamp(tz)?)\b/i.test(type)) return 'date'
  return isNumericType(type) || /^number\b/i.test(type) ? 'number' : 'text'
}

export function findMatches(cells: SearchCell[], text: string, sensitive: boolean): Match[] {
  if (!text) return []
  const pattern = new RegExp(text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), sensitive ? 'gu' : 'giu')
  const matches: Match[] = []
  for (const cell of cells) {
    for (const hit of cell.text.matchAll(pattern)) {
      const start = hit.index!
      matches.push({ ...cell, start, end: start + hit[0].length })
    }
  }
  return matches
}

export function nextMatch(index: number, length: number, reverse = false): number {
  if (!length) return -1
  return (index + (reverse ? length - 1 : 1)) % length
}

export function markedCells(matches: Match[], index: number): MarkedCells {
  const cells: MarkedCells = new Map()
  let last = 0
  matches.forEach((m, i) => {
    const id = m.row + ':' + m.col
    if (!cells.has(id)) { cells.set(id, []); last = 0 }
    const parts = cells.get(id)!
    parts.push({ text: m.text.slice(last, m.start) }, { text: m.text.slice(m.start, m.end), hit: true, current: index === i })
    last = m.end
    const next = matches[i + 1]
    if (next?.row !== m.row || next.col !== m.col) parts.push({ text: m.text.slice(last) })
  })
  return cells
}

/** Gabungkan semua penggantian per sel sebelum meneruskan ke edit buffer. */
export function replacements(matches: Match[], replacement: string): SearchCell[] {
  const cells = new Map<string, SearchCell>()
  for (const match of [...matches].reverse()) {
    if (!match.editable) continue
    const id = match.row + ':' + match.col
    const cell = cells.get(id) ?? { ...match }
    cell.text = cell.text.slice(0, match.start) + replacement + cell.text.slice(match.end)
    cells.set(id, cell)
  }
  return [...cells.values()]
}

/** Pertahankan satu istilah literal saat hasil Find data dibuka di Filter rows. */
export function gridSearchTerm(term: string): string {
  if (!/[\s,"]|^[=~!^$<>]|^(null|empty|today|yesterday)$/i.test(term)) return term
  return '"' + term.replace(/["\\]/g, '\\$&') + '"'
}

export function matchParts(value: string, term: string): string[] {
  const escaped = term.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  return escaped ? value.split(new RegExp('(' + escaped + ')', 'igu')) : [value]
}
