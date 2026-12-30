// Export halaman grid ke clipboard (KD-D4). Export ke file ditulis backend
// (`dbExport`); di sini hanya baris yang sudah ada di layar. XLSX hanya ke file.
import type { CellValue, Column, CsvOptions, DbKind, ExportFormat } from './api'
import { isNonFinite } from './cells'

function plain(v: CellValue): string | number | boolean | null {
  if (v === null || typeof v !== 'object') return v
  if ('binary' in v) return null
  if (isNonFinite(v)) return v.float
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

/** Nama kembar diberi akhiran: `id, id, id_2, id` menjadi `id, id_3, id_2, id_4`. Sama dengan `unique_names` di Rust. */
export function uniqueNames(names: string[]): string[] {
  const used = new Set(names)
  const seen = new Set<string>()
  return names.map((name) => {
    if (!seen.has(name)) {
      seen.add(name)
      return name
    }
    let n = 2
    while (used.has(`${name}_${n}`)) n++
    used.add(`${name}_${n}`)
    return `${name}_${n}`
  })
}

/** Ditulis manual: objek JavaScript memindahkan kunci berupa angka ke depan. */
export function toJson(columns: Column[], rows: CellValue[][]): string {
  if (!rows.length) return '[]'
  const names = uniqueNames(columns.map((c) => c.name))
  const row = (r: CellValue[]) => `  {\n${names.map((n, i) => `    ${JSON.stringify(n)}: ${JSON.stringify(plain(r[i] ?? null))}`).join(',\n')}\n  }`
  return `[\n${rows.map(row).join(',\n')}\n]`
}

function sqlLiteral(v: CellValue, kind: DbKind): string {
  // Sama dengan `float::literal` di Rust: SQLite menyimpan teks 'Infinity' sebagai TEXT.
  if (isNonFinite(v) && kind === 'sqlite') return v.float === 'NaN' ? 'NULL' : v.float.replace('Infinity', '9e999')
  const p = plain(v)
  if (p === null) return 'NULL'
  if (typeof p === 'number') return String(p)
  if (typeof p === 'boolean') return p ? 'TRUE' : 'FALSE'
  return `'${p.replace(/'/g, "''")}'`
}

/** Satu INSERT per baris. Identifier diberi tanda kutip sesuai dialek. */
export function toInsert(table: string, columns: Column[], rows: CellValue[][], kind: DbKind): string {
  const quote = kind === 'mysql' || kind === 'mariadb' ? '`' : '"'
  const q = (s: string) => `${quote}${s.split(quote).join(quote + quote)}${quote}`
  const cols = uniqueNames(columns.map((c) => c.name)).map(q).join(', ')
  return rows.map((r) => `INSERT INTO ${q(table)} (${cols}) VALUES (${r.map((v) => sqlLiteral(v, kind)).join(', ')});`).join('\n')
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
  return rows.some((r) => r.some((v) => v !== null && typeof v === 'object' && !isNonFinite(v)))
}

export const CSV_DEFAULTS: CsvOptions = { delimiter: ',', header: true, nullAs: '' }

/** Satu karakter yang tidak dipakai untuk mengutip atau memisah baris. */
export function validDelimiter(d: string): boolean {
  return [...d].length === 1 && !/["\r\n]/.test(d)
}

export function formatPage(format: ExportFormat, table: string, columns: Column[], rows: CellValue[][], kind: DbKind, csv: CsvOptions = CSV_DEFAULTS): string {
  if (format === 'csv') return toCsv(columns, rows, csv.delimiter, csv.header, csv.nullAs)
  if (format === 'json') return toJson(columns, rows)
  if (format === 'markdown') return toMarkdown(columns, rows)
  return toInsert(table, columns, rows, kind)
}

export function fileExtension(format: ExportFormat): string {
  if (format === 'insert') return 'sql'
  if (format === 'markdown') return 'md'
  return format
}
