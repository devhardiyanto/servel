import type { EnvKeys, EnvLine } from './api'

export function lineRange(anchor: number, end: number): [number, number] {
  return [Math.min(anchor, end), Math.max(anchor, end)]
}

/** Baris terpilih: `picks` (Ctrl+Klik) bila ada, selain itu blok `range`. */
export function isPicked(line: number, range: [number, number], picks: number[]): boolean {
  return picks.length ? picks.includes(line) : line >= range[0] && line <= range[1]
}

export function selectedLines(lines: EnvLine[], range: [number, number], picks: number[] = []): EnvLine[] {
  return lines.filter(row => !row.comment && row.key && isPicked(row.line, range, picks))
}

/** Ctrl+Klik menambah atau melepas satu baris. Pilihan pertama memakai blok yang sedang terpilih sebagai awal. */
export function togglePick(picks: number[], range: [number, number], line: number): number[] {
  const base = picks.length || !range[0] ? picks : Array.from({ length: range[1] - range[0] + 1 }, (_, i) => range[0] + i)
  const next = base.includes(line) ? base.filter(x => x !== line) : [...base, line]
  return next.sort((a, b) => a - b)
}

/** Rentang yang dikirim ke backend: blok, atau baris pertama sampai terakhir dari pilihan lepas. */
export function pickBounds(range: [number, number], picks: number[]): [number, number] {
  return picks.length ? [picks[0], picks[picks.length - 1]] : range
}

/** `6 lines, 13 to 18`. */
export function selectionCount(range: [number, number], picks: number[], count: number): string {
  const lines = `${count} line${count === 1 ? '' : 's'}`
  if (picks.length > 1) return `${lines}: ${picks.join(', ')}`
  const [from, to] = picks.length ? [picks[0], picks[0]] : range
  return from === to ? `Line ${from}` : `${lines}, ${from} to ${to}`
}

/** Hapus pilihan None dan key yang tidak lagi ada dalam blok terpilih. */
export function mappedKeys(keys: EnvKeys, selected: EnvLine[]): EnvKeys {
  const names = new Set(selected.map(row => row.key))
  return Object.fromEntries(Object.entries(keys).filter(([, name]) => name && names.has(name)))
}

const DRIVERS: Record<string, string[]> = {
  mysql: ['mysql', 'mariadb'], mariadb: ['mariadb', 'mysql'], postgres: ['postgres', 'postgresql', 'pgsql'], sqlite: ['sqlite'],
  mssql: ['sqlsrv', 'mssql', 'sqlserver'], redis: ['redis', 'rediss'], mongodb: ['mongodb', 'mongodb+srv'],
}

/** Dari mana tipe koneksi ditebak (KD-C8). Kosong bila tipe diganti pengguna. */
export function guessSource(kind: string, rows: EnvLine[], keys: EnvKeys): string {
  const known = (value: string) => DRIVERS[kind]?.includes(value.trim().toLowerCase())
  const named = rows.find(row => /(^|_)(CONNECTION|DRIVER|CLIENT|DIALECT)$/i.test(row.key ?? '') && !row.secret && known(row.value))
  if (named) return `${named.key}=${named.value.trim()}`
  const url = rows.find(row => row.key && row.key === keys.url)
  if (url) return url.key!
  const prefix = { postgres: /^(PG|POSTGRES)/i, mysql: /^MYSQL/i, mariadb: /^MARIADB/i, redis: /^REDIS/i, mongodb: /^MONGO/i, mssql: /^(MSSQL|SQLSRV)/i }[kind]
  return rows.find(row => row.key && prefix?.test(row.key))?.key ?? ''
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
