// Export halaman grid ke clipboard (KD-D4). Export ke file ditulis backend
// (`dbExport`); di sini hanya baris yang sudah ada di layar. XLSX hanya ke file.
import type { CellValue, Column, CsvOptions, ExportFormat } from './api'

function plain(v: CellValue): string | number | boolean | null {
  if (v === null || typeof v !== 'object') return v
  if ('binary' in v) return null
  return v.truncated
}

export function csvField(v: CellValue, delimiter = ',', nullAs = ''): string {
  const p = plain(v)
  if (p === null) return nullAs
  const s = String(p)
  return s.includes(delimiter) || /["\r\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s
}

export function toCsv(columns: Column[], rows: CellValue[][], delimiter = ',', header = true, nullAs = ''): string {
  const lines: string[] = []
  if (header) lines.push(columns.map((c) => csvField(c.name, delimiter)).join(delimiter))
  for (const r of rows) lines.push(r.map((v) => csvField(v, delimiter, nullAs)).join(delimiter))
  return lines.join('\r\n')
}

export function toJson(columns: Column[], rows: CellValue[][]): string {
  return JSON.stringify(rows.map((r) => Object.fromEntries(columns.map((c, i) => [c.name, plain(r[i] ?? null)]))), null, 2)
}

function sqlLiteral(v: CellValue): string {
  const p = plain(v)
  if (p === null) return 'NULL'
  if (typeof p === 'number') return String(p)
  if (typeof p === 'boolean') return p ? 'TRUE' : 'FALSE'
  return `'${p.replace(/'/g, "''")}'`
}

/** Satu INSERT per baris. Identifier diberi tanda kutip sesuai dialek. */
export function toInsert(table: string, columns: Column[], rows: CellValue[][], quote: '`' | '"' = '`'): string {
  const q = (s: string) => `${quote}${s.split(quote).join(quote + quote)}${quote}`
  const cols = columns.map((c) => q(c.name)).join(', ')
  return rows.map((r) => `INSERT INTO ${q(table)} (${cols}) VALUES (${r.map(sqlLiteral).join(', ')});`).join('\n')
}

function mdField(v: CellValue): string {
  const p = plain(v)
  if (p === null) return 'NULL'
  return String(p).replace(/\\/g, '\\\\').replace(/\|/g, '\\|').replace(/\r\n|\r|\n/g, '<br>')
}

/** Tabel Markdown. Sama dengan export file dari backend. */
export function toMarkdown(columns: Column[], rows: CellValue[][]): string {
  const head = `| ${columns.map((c) => mdField(c.name)).join(' | ')} |\n|${' --- |'.repeat(columns.length)}`
  return [head, ...rows.map((r) => `| ${r.map(mdField).join(' | ')} |`)].join('\n')
}

/** Indeks tampilan grid menjadi indeks baris halaman. Baris baru (di atas) dilewati. */
export function pageRowIndices(selected: number[], insertCount: number): number[] {
  return selected.filter((i) => i >= insertCount).map((i) => i - insertCount).sort((a, b) => a - b)
}

/** Baris berisi nilai yang tidak lengkap (biner, terpotong): export file memuat nilai penuh. */
export function hasPartialValues(rows: CellValue[][]): boolean {
  return rows.some((r) => r.some((v) => v !== null && typeof v === 'object'))
}

export const CSV_DEFAULTS: CsvOptions = { delimiter: ',', header: true, nullAs: '' }

/** Satu karakter yang tidak dipakai untuk mengutip atau memisah baris. */
export function validDelimiter(d: string): boolean {
  return [...d].length === 1 && !/["\r\n]/.test(d)
}

export function formatPage(format: ExportFormat, table: string, columns: Column[], rows: CellValue[][], quote: '`' | '"', csv: CsvOptions = CSV_DEFAULTS): string {
  if (format === 'csv') return toCsv(columns, rows, csv.delimiter, csv.header, csv.nullAs)
  if (format === 'json') return toJson(columns, rows)
  if (format === 'markdown') return toMarkdown(columns, rows)
  return toInsert(table, columns, rows, quote)
}

export function fileExtension(format: ExportFormat): string {
  if (format === 'insert') return 'sql'
  if (format === 'markdown') return 'md'
  return format
}
