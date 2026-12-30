// WHERE dan ORDER BY di toolbar grid (KD-D1, D3). Backend menerima filter
// terstruktur (`Filter[]`, `Sort[]`), bukan SQL bebas, jadi teks di sini
// dibaca menjadi bentuk itu dan ditulis balik dengan cara yang sama.
import type { Filter, FilterOp, Sort } from './api'
import { nonFinite } from './cells'

export type Parsed<T> = { ok: true; value: T } | { ok: false; error: string }

const HELP = "Write conditions like status = 'open' AND amount > 10, joined with AND."

interface Tok { t: 'id' | 'str' | 'num' | 'op' | 'word' | 'lp' | 'rp' | 'comma'; v: string }

function tokenize(text: string): Tok[] | string {
  const out: Tok[] = []
  let i = 0
  while (i < text.length) {
    const c = text[i]
    if (/\s/.test(c)) { i++; continue }
    if (c === "'") {
      let s = ''
      i++
      for (;;) {
        if (i >= text.length) return 'A quoted value is missing its closing quote.'
        if (text[i] === "'" && text[i + 1] === "'") { s += "'"; i += 2; continue }
        if (text[i] === "'") { i++; break }
        s += text[i++]
      }
      out.push({ t: 'str', v: s })
      continue
    }
    if (c === '`' || c === '"') {
      const end = text.indexOf(c, i + 1)
      if (end < 0) return 'A quoted column name is missing its closing quote.'
      out.push({ t: 'id', v: text.slice(i + 1, end) })
      i = end + 1
      continue
    }
    const two = text.slice(i, i + 2)
    if (two === '!=' || two === '<>' || two === '<=' || two === '>=') { out.push({ t: 'op', v: two }); i += 2; continue }
    if (c === '=' || c === '<' || c === '>') { out.push({ t: 'op', v: c }); i++; continue }
    if (c === '(') { out.push({ t: 'lp', v: c }); i++; continue }
    if (c === ')') { out.push({ t: 'rp', v: c }); i++; continue }
    if (c === ',') { out.push({ t: 'comma', v: c }); i++; continue }
    const num = /^-?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?/i.exec(text.slice(i))
    if (num && (c === '-' || /\d|\./.test(c))) { out.push({ t: 'num', v: num[0] }); i += num[0].length; continue }
    const word = /^(?:[+-]inf(?:inity)?\b|[A-Za-z_][\w$.]*)/i.exec(text.slice(i))
    if (word) { out.push({ t: 'word', v: word[0] }); i += word[0].length; continue }
    return `Kova can't read "${text.slice(i, i + 12)}". ${HELP}`
  }
  return out
}

const isWord = (t: Tok | undefined, w: string) => !!t && t.t === 'word' && t.v.toUpperCase() === w

function valueOf(t: Tok | undefined): string | null | undefined {
  if (!t) return undefined
  if (t.t === 'str' || t.t === 'num') return t.v
  if (t.t === 'word') return t.v.toUpperCase() === 'NULL' ? null : t.v
  return undefined
}

/** Tanpa kutip berarti angka, `'Infinity'` berarti teks: SQLite bisa menyimpan keduanya. */
const isSpecial = (t: Tok | undefined): boolean => t?.t === 'word' && nonFinite(t.v) !== null

/** Pola LIKE yang bisa diwakili filter: `%x%`, `x%`, `%x`. */
function likeOp(pattern: string): { op: FilterOp; value: string } | null {
  const start = pattern.startsWith('%')
  const suffix = pattern.match(/(\\*)%$/)
  const end = !!suffix && suffix[1].length % 2 === 0 && pattern.length > 1
  const encoded = pattern.slice(start ? 1 : 0, end ? -1 : undefined)
  if (/(?:^|[^\\])(?:\\\\)*[%_]/.test(encoded)) return null
  const inner = encoded.replace(/\\([\\%_])/g, '$1')
  if (start && end) return { op: 'contains', value: inner }
  if (end) return { op: 'starts', value: inner }
  if (start) return { op: 'ends', value: inner }
  return { op: 'eq', value: inner }
}

type InValue = string | { float: string }

const CMP: Record<string, FilterOp> = { '=': 'eq', '!=': 'ne', '<>': 'ne', '<': 'lt', '>': 'gt', '<=': 'le', '>=': 'ge' }

/**
 * Baca teks WHERE. Didukung: `kolom op nilai` (=, !=, <>, <, >, <=, >=),
 * `LIKE 'x%'`, `IS [NOT] NULL`, `IN (a, b)`, digabung dengan AND.
 * Nilai `IN` dikirim sebagai JSON array berisi string, atau `{ float }`.
 */
export function parseWhere(text: string): Parsed<Filter[]> {
  if (!text.trim()) return { ok: true, value: [] }
  const toks = tokenize(text)
  if (typeof toks === 'string') return { ok: false, error: toks }
  const filters: Filter[] = []
  let i = 0
  while (i < toks.length) {
    const col = toks[i]
    if (!col || (col.t !== 'id' && col.t !== 'word')) return { ok: false, error: `Expected a column name. ${HELP}` }
    if (isWord(col, 'OR')) return { ok: false, error: 'OR is not supported here. Use AND, or one condition per filter.' }
    const column = col.v
    i++
    const nx = toks[i]
    if (nx?.t === 'op') {
      const v = valueOf(toks[i + 1])
      if (v === undefined) return { ok: false, error: `${column} ${nx.v} needs a value.` }
      if (v === null) {
        if (nx.v === '=') filters.push({ column, op: 'null', value: null })
        else if (CMP[nx.v] === 'ne') filters.push({ column, op: 'notNull', value: null })
        else return { ok: false, error: `${column} ${nx.v} NULL is never true. Use IS NULL.` }
      } else filters.push({ column, op: CMP[nx.v], value: v, ...(isSpecial(toks[i + 1]) ? { float: true } : {}) })
      i += 2
    } else if (isWord(nx, 'IS')) {
      if (isWord(toks[i + 1], 'NULL')) { filters.push({ column, op: 'null', value: null }); i += 2 }
      else if (isWord(toks[i + 1], 'NOT') && isWord(toks[i + 2], 'NULL')) { filters.push({ column, op: 'notNull', value: null }); i += 3 }
      else return { ok: false, error: `Write ${column} IS NULL or ${column} IS NOT NULL.` }
    } else if (isWord(nx, 'LIKE') || (isWord(nx, 'NOT') && isWord(toks[i + 1], 'LIKE'))) {
      const negate = isWord(nx, 'NOT')
      const p = toks[i + (negate ? 2 : 1)]
      if (!p || p.t !== 'str') return { ok: false, error: `LIKE needs a quoted pattern, for example ${column} LIKE '%text%'.` }
      const l = likeOp(p.v)
      if (!l) return { ok: false, error: "LIKE supports 'text%', '%text' and '%text%' only." }
      if (negate && l.op !== 'contains') return { ok: false, error: "NOT LIKE supports the '%text%' pattern." }
      filters.push({ column, op: negate ? 'notContains' : l.op, value: l.value })
      i += negate ? 3 : 2
    } else if (isWord(nx, 'IN')) {
      if (toks[i + 1]?.t !== 'lp') return { ok: false, error: `IN needs a list, for example ${column} IN (1, 2).` }
      const vals: InValue[] = []
      let j = i + 2
      for (;;) {
        const v = valueOf(toks[j])
        if (v === undefined || v === null) return { ok: false, error: `IN needs a list of values, for example ${column} IN (1, 2).` }
        vals.push(isSpecial(toks[j]) ? { float: v } : v)
        j++
        if (toks[j]?.t === 'comma') { j++; continue }
        if (toks[j]?.t === 'rp') { j++; break }
        return { ok: false, error: 'The IN list is missing its closing parenthesis.' }
      }
      filters.push({ column, op: 'in', value: JSON.stringify(vals) })
      i = j
    } else {
      return { ok: false, error: `Expected an operator after ${column}. ${HELP}` }
    }
    if (i < toks.length) {
      if (isWord(toks[i], 'AND')) { i++; if (i >= toks.length) return { ok: false, error: 'AND needs a condition after it.' }; continue }
      if (isWord(toks[i], 'OR')) return { ok: false, error: 'OR is not supported here. Use AND, or one condition per filter.' }
      return { ok: false, error: `Expected AND before "${toks[i].v}".` }
    }
  }
  return { ok: true, value: filters }
}

const NUM = /^-?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i

export function quoteValue(v: string, asNumber = true): string {
  if (asNumber && NUM.test(v) && !/^-?0\d/.test(v)) return v
  return `'${v.replace(/'/g, "''")}'`
}

export function quoteIdent(name: string): string {
  return /^[A-Za-z_][\w$]*$/.test(name) ? name : `\`${name}\``
}

export function formatFilter(f: Filter): string {
  const c = quoteIdent(f.column)
  const v = f.value ?? ''
  const pattern = v.replace(/[\\%_]/g, (char) => '\\' + char)
  switch (f.op) {
    case 'null': return `${c} IS NULL`
    case 'notNull': return `${c} IS NOT NULL`
    case 'contains': return `${c} LIKE ${quoteValue(`%${pattern}%`, false)}`
    case 'notContains': return `${c} NOT LIKE ${quoteValue(`%${pattern}%`, false)}`
    case 'starts': return `${c} LIKE ${quoteValue(`${pattern}%`, false)}`
    case 'ends': return `${c} LIKE ${quoteValue(`%${pattern}`, false)}`
    case 'in': {
      let vals: InValue[] = []
      try { vals = JSON.parse(v) as InValue[] } catch { vals = v.split(',') }
      return `${c} IN (${vals.map((x) => (typeof x === 'object' ? x.float : quoteValue(String(x)))).join(', ')})`
    }
    default: {
      const ops: Record<string, string> = { eq: '=', ne: '!=', lt: '<', gt: '>', le: '<=', ge: '>=' }
      return `${c} ${ops[f.op]} ${f.float ? v : quoteValue(v)}`
    }
  }
}

export function formatWhere(filters: Filter[]): string {
  return filters.map(formatFilter).join(' AND ')
}

/** Tambah atau ganti filter untuk satu kolom (filter cepat dari header). */
export function withFilter(filters: Filter[], f: Filter): Filter[] {
  return [...filters.filter((x) => x.column !== f.column), f]
}

/** Baca `due_at DESC, id`. */
export function parseOrderBy(text: string): Parsed<Sort[]> {
  const parts = text.split(',').map((s) => s.trim()).filter(Boolean)
  const out: Sort[] = []
  for (const p of parts) {
    const m = /^(`[^`]+`|"[^"]+"|[A-Za-z_][\w$.]*)(?:\s+(ASC|DESC))?$/i.exec(p)
    if (!m) return { ok: false, error: `Kova can't read "${p}". Write column names with ASC or DESC, separated by commas.` }
    const column = /^[`"]/.test(m[1]) ? m[1].slice(1, -1) : m[1]
    out.push({ column, desc: (m[2] ?? '').toUpperCase() === 'DESC' })
  }
  return { ok: true, value: out }
}

export function formatOrderBy(sorts: Sort[]): string {
  return sorts.map((s) => `${quoteIdent(s.column)}${s.desc ? ' DESC' : ''}`).join(', ')
}

/**
 * Klik header: naik, turun, lalu tanpa urutan. Dengan Shift kolom ditambah
 * ke urutan yang ada; tanpa Shift urutan diganti kolom ini saja.
 */
export function toggleSort(sorts: Sort[], column: string, multi: boolean): Sort[] {
  const cur = sorts.find((s) => s.column === column)
  const next: Sort | null = !cur ? { column, desc: false } : !cur.desc ? { column, desc: true } : null
  if (!multi) return next ? [next] : []
  if (!cur) return [...sorts, next!]
  return next ? sorts.map((s) => (s.column === column ? next : s)) : sorts.filter((s) => s.column !== column)
}
