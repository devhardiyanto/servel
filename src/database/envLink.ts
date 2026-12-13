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

/** Hitung ulang hanya saat pemetaan berubah. URL rahasia tidak perlu dibuka oleh UI. */
export function remoteMapping(keys: EnvKeys, selected: EnvLine[]): boolean {
  let host = selected.find(row => row.key === keys.host)?.value.trim()
  if (!host && keys.url) {
    const row = selected.find(line => line.key === keys.url)
    if (!row || row.secret) return true
    try {
      const url = new URL(row.value)
      if (url.protocol === 'mongodb+srv:') return true
      host = url.hostname
    } catch { return true }
  }
  return !host || !/^(?:localhost|127(?:\.\d{1,3}){3}|::1|\[::1\])$/i.test(host)
}

/** Pertahankan nama key saat posisi baris bergeser, termasuk key yang hilang. */
export function editLines(lines: EnvLine[], range: [number, number], keys: EnvKeys): EnvLine[] {
  const names = new Set(Object.values(keys))
  return lines.filter(row => row.key && !row.comment &&
    (names.has(row.key) || (row.line >= range[0] && row.line <= range[1])))
}
