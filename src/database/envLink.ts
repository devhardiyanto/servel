import type { EnvKeys, EnvLine } from './api'

export function lineRange(anchor: number, end: number): [number, number] {
  return [Math.min(anchor, end), Math.max(anchor, end)]
}

export function selectedLines(lines: EnvLine[], range: [number, number]): EnvLine[] {
  return lines.filter(row => !row.comment && row.key && row.line >= range[0] && row.line <= range[1])
}

/** Hapus pilihan None dan key yang tidak lagi ada dalam blok terpilih. */
export function mappedKeys(keys: EnvKeys, selected: EnvLine[]): EnvKeys {
  const names = new Set(selected.map(row => row.key))
  return Object.fromEntries(Object.entries(keys).filter(([, name]) => name && names.has(name)))
}

export function previewValue(key: string | null | undefined, selected: EnvLine[]): string {
  const row = selected.find(line => line.key === key)
  if (!row) return ''
  return row.secret ? 'hidden' : row.value
}
