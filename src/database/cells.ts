// Format nilai sel grid (KD-D1, D3): teks tampilan, NULL, biner, teks
// terpotong, dan mengubah input pengguna kembali ke CellValue.
import type { CellValue, Column, NonFinite } from './api'

export type CellKind = 'null' | 'text' | 'number' | 'bool' | 'binary' | 'truncated'

export function isNonFinite(v: CellValue): v is { float: NonFinite } {
  return v !== null && typeof v === 'object' && 'float' in v
}

/** `inf`, `Infinity`, `-inf`, `NaN`, tanpa membedakan huruf besar. Sama dengan `NonFinite::parse` di Rust. */
export function nonFinite(text: string): NonFinite | null {
  const s = text.trim().toLowerCase()
  if (s === 'nan') return 'NaN'
  if (/^\+?inf(inity)?$/.test(s)) return 'Infinity'
  return /^-inf(inity)?$/.test(s) ? '-Infinity' : null
}

export function cellKind(v: CellValue): CellKind {
  if (v === null) return 'null'
  if (typeof v === 'string') return 'text'
  if (typeof v === 'number' || isNonFinite(v)) return 'number'
  if (typeof v === 'boolean') return 'bool'
  if ('binary' in v) return 'binary'
  return 'truncated'
}

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`
  const units = ['KB', 'MB', 'GB', 'TB']
  let v = n / 1024
  let i = 0
  while (v >= 1024 && i < units.length - 1) { v /= 1024; i++ }
  return `${v >= 10 ? Math.round(v) : Math.round(v * 10) / 10} ${units[i]}`
}

/** Teks satu baris untuk sel grid. Baris baru diganti simbol supaya tinggi baris tetap. */
export function cellText(v: CellValue): string {
  switch (cellKind(v)) {
    case 'null': return 'NULL'
    case 'bool': return v ? 'true' : 'false'
    case 'number': return editText(v)
    case 'binary': return `binary · ${formatBytes((v as { binary: number }).binary)}`
    case 'truncated': return oneLine((v as { truncated: string }).truncated) + '…'
    default: return oneLine(v as string)
  }
}

function oneLine(s: string): string {
  return s.length > 300 ? s.slice(0, 300).replace(/\r?\n/g, '↵') : s.replace(/\r?\n/g, '↵')
}

/** Nilai yang tidak lengkap di grid: harus dibuka lewat panel sel. */
export function needsViewer(v: CellValue): boolean {
  const k = cellKind(v)
  return k === 'binary' || k === 'truncated' || (k === 'text' && ((v as string).length > 300 || /\n/.test(v as string)))
}

const INT = /^(tiny|small|medium|big)?int(eger)?\b|^(small|big)?serial\b|^int[248]\b|^integer\b/i
const FLOAT = /^(float|double|real)\b|^float[48]\b/i
const DECIMAL = /^(decimal|numeric|money)\b/i
const BOOL = /^(bool|boolean)\b|^tinyint\(1\)/i

export function isNumericType(type: string): boolean {
  const t = type.trim()
  return INT.test(t) || FLOAT.test(t) || DECIMAL.test(t)
}

export function isBoolType(type: string): boolean {
  return BOOL.test(type.trim())
}

/** Rata kanan di grid. NULL di kolom angka ikut rata kanan supaya kolomnya tetap lurus. */
export function alignRight(type: string, v: CellValue): boolean {
  return cellKind(v) === 'number' || (isNumericType(type) && !isBoolType(type))
}

const PLAIN_NUMBER = /^-?\d+(\.\d+)?$/

/** `1200.50` menjadi `1,200.50`. Digit tidak dibulatkan. */
export function groupDigits(s: string): string {
  const [whole, fraction] = s.split('.')
  const grouped = whole.replace(/\B(?=(\d{3})+(?!\d))/g, ',')
  return fraction === undefined ? grouped : `${grouped}.${fraction}`
}

/**
 * Teks sel untuk tampilan grid. Kolom desimal dan float memakai pemisah
 * ribuan; id dan bilangan bulat lain ditampilkan apa adanya.
 */
export function displayText(v: CellValue, type: string): string {
  const t = type.trim()
  if ((typeof v === 'number' || typeof v === 'string') && (DECIMAL.test(t) || FLOAT.test(t))) {
    const s = String(v)
    if (PLAIN_NUMBER.test(s)) return groupDigits(s)
  }
  return cellText(v)
}

/** Teks awal editor sel. NULL menjadi kosong (tombol Set NULL terpisah). */
export function editText(v: CellValue): string {
  if (v === null) return ''
  if (isNonFinite(v)) return v.float
  if (typeof v === 'object') return 'truncated' in v ? v.truncated : ''
  return String(v)
}

/**
 * Teks dari editor menjadi CellValue sesuai tipe kolom. Angka bulat yang
 * aman dikirim sebagai number; decimal tetap string supaya presisi terjaga.
 * Teks yang tidak berubah mengembalikan `current` apa adanya: `Infinity` bisa berupa
 * float atau teks, dan hanya nilai aslinya yang tahu.
 */
export function parseInput(text: string, column: Pick<Column, 'type'>, current: CellValue = null): CellValue {
  if (current !== null && cellKind(current) !== 'binary' && cellKind(current) !== 'truncated' && editText(current) === text) return current
  const t = column.type.trim()
  const s = text.trim()
  if (isBoolType(t)) {
    if (/^(true|t|1|yes)$/i.test(s)) return /^tinyint/i.test(t) ? 1 : true
    if (/^(false|f|0|no)$/i.test(s)) return /^tinyint/i.test(t) ? 0 : false
    return text
  }
  if (INT.test(t) && /^-?\d+$/.test(s)) {
    const n = Number(s)
    return Number.isSafeInteger(n) ? n : s
  }
  const special = FLOAT.test(t) || DECIMAL.test(t) ? nonFinite(s) : null
  if (special) return { float: special }
  if (FLOAT.test(t) && s !== '' && /^-?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i.test(s)) {
    const n = Number(s)
    // `1e999` di luar jangkauan: sebagai number ia menjadi null di JSON. Database yang memutuskan.
    return Number.isFinite(n) ? n : s
  }
  return text
}

export function sameValue(a: CellValue | undefined, b: CellValue | undefined): boolean {
  if (a === b) return true
  if (a === undefined || b === undefined || a === null || b === null) return false
  if (typeof a === 'object' || typeof b === 'object') return JSON.stringify(a) === JSON.stringify(b)
  // 18 dan '18' dianggap sama: grid tidak tahu tipe asli setiap nilai.
  return String(a) === String(b)
}

/** JSON dirapikan, atau null bila teks bukan objek/array JSON. */
export function prettyJson(text: string): string | null {
  const s = text.trim()
  if (!(s.startsWith('{') || s.startsWith('['))) return null
  try {
    return JSON.stringify(JSON.parse(s), null, 2)
  } catch {
    return null
  }
}

/** Hex dump (16 byte per baris) dari base64. Dibatasi `max` byte. */
export function base64ToHex(b64: string, max = 4096): string {
  let bin: string
  try {
    bin = atob(b64)
  } catch {
    return ''
  }
  const n = Math.min(bin.length, max)
  const lines: string[] = []
  for (let i = 0; i < n; i += 16) {
    const bytes: string[] = []
    let ascii = ''
    for (let j = i; j < Math.min(i + 16, n); j++) {
      const c = bin.charCodeAt(j)
      bytes.push(c.toString(16).padStart(2, '0'))
      ascii += c >= 32 && c < 127 ? bin[j] : '.'
    }
    lines.push(`${i.toString(16).padStart(8, '0')}  ${bytes.join(' ').padEnd(47)}  ${ascii}`)
  }
  if (bin.length > n) lines.push(`… ${bin.length - n} more bytes`)
  return lines.join('\n')
}

/** Base64 dari teks (UTF-8), supaya nilai teks juga bisa dilihat sebagai hex. */
export function textToBase64(text: string): string {
  const bytes = new TextEncoder().encode(text)
  let bin = ''
  for (const b of bytes) bin += String.fromCharCode(b)
  return btoa(bin)
}
