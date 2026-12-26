// Fungsi murni untuk Inspector Laravel (batch dari src-tauri/src/dumps/inspector.php).

export interface InspectEvent {
  type: 'query' | 'job' | 'mail' | 'log' | 'exception' | 'view' | 'route'
  /** Milidetik sejak awal request atau job. */
  at: number
  sql?: string
  bindings?: unknown[]
  ms?: number | null
  connection?: string | null
  name?: string
  queue?: string | null
  state?: 'processed' | 'failed'
  error?: string | null
  subject?: string
  to?: string[]
  level?: string
  message?: string
  class?: string
  file?: string
  line?: number
  /** view: data yang dikirim, nama => ringkasan. */
  data?: Record<string, string>
  /** route: Controller@method. */
  action?: string
}

export interface InspectRequest {
  method?: string
  uri?: string
  url?: string
  job?: string
  queue?: string | null
  action?: string
  headers?: Record<string, string>
  cookies?: Record<string, string>
  contentType?: string
  body?: string
  bodySkipped?: string
  fields?: string[]
  replay?: boolean
}

export interface InspectBatch {
  id: string
  time: number
  ms: number
  request: InspectRequest | null
  command: string | null
  status: number | null
  events: InspectEvent[]
  dropped: number
}

/** Batas pengulangan query yang sama sebelum ditandai kemungkinan N+1. */
export const N_PLUS_ONE_MIN = 3

/** Query yang sama (SQL dengan `?`, binding berbeda) yang diulang dalam satu batch. */
export function repeatedQueries(events: InspectEvent[], min = N_PLUS_ONE_MIN): Map<string, number> {
  const counts = new Map<string, number>()
  for (const e of events) {
    if (e.type !== 'query' || !e.sql) continue
    const key = e.sql.replace(/\s+/g, ' ').trim()
    counts.set(key, (counts.get(key) ?? 0) + 1)
  }
  for (const [k, n] of counts) if (n < min) counts.delete(k)
  return counts
}

export interface BatchSummary {
  title: string
  queries: number
  queryMs: number
  nPlusOne: number
  logs: number
  mails: number
  jobs: number
  exceptions: number
  failed: boolean
}

export function summarize(b: InspectBatch): BatchSummary {
  const count = (t: InspectEvent['type']) => b.events.filter((e) => e.type === t).length
  const queryMs = b.events.filter((e) => e.type === 'query').reduce((s, e) => s + (e.ms ?? 0), 0)
  const r = b.request
  const title = r?.uri ? `${r.method ?? ''} ${r.uri}`.trim() : r?.job ? r.job : b.command ?? 'Request'
  const failed =
    (b.status ?? 0) >= 500 || b.events.some((e) => e.type === 'exception' || (e.type === 'job' && e.state === 'failed'))
  return {
    title,
    queries: count('query'),
    queryMs: Math.round(queryMs * 100) / 100,
    nPlusOne: repeatedQueries(b.events).size,
    logs: count('log'),
    mails: count('mail'),
    jobs: count('job'),
    exceptions: count('exception'),
    failed,
  }
}

/** Ringkasan satu baris untuk daftar: "12 queries · 1 possible N+1 · 2 logs". */
export function summaryLine(s: BatchSummary): string {
  const parts: string[] = []
  const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`
  if (s.queries) parts.push(`${plural(s.queries, 'query', 'queries')} (${s.queryMs} ms)`)
  if (s.nPlusOne) parts.push(plural(s.nPlusOne, 'possible N+1', 'possible N+1s'))
  if (s.jobs) parts.push(plural(s.jobs, 'job', 'jobs'))
  if (s.mails) parts.push(plural(s.mails, 'mail', 'mails'))
  if (s.logs) parts.push(plural(s.logs, 'log', 'logs'))
  if (s.exceptions) parts.push(plural(s.exceptions, 'exception', 'exceptions'))
  return parts.join(' · ') || 'Nothing recorded'
}

/** Binding untuk ditampilkan: string dikutip, null apa adanya. */
export function formatBinding(v: unknown): string {
  if (v === null || v === undefined) return 'null'
  if (typeof v === 'string') return `'${v}'`
  return String(v)
}

// NB1: penanda query lambat, duplikat, N+1

export const SLOW_DEFAULT_MS = 100

function sqlKey(e: InspectEvent): string {
  return (e.sql ?? '').replace(/\s+/g, ' ').trim()
}

export interface QueryMarks {
  /** Query >= ambang. */
  slow: Set<InspectEvent>
  /** SQL + binding sama persis, lebih dari sekali: kunci => jumlah. */
  dup: Map<string, number>
  /** SQL sama dengan binding berbeda, >= N_PLUS_ONE_MIN kali: kunci => jumlah. */
  nPlusOne: Map<string, number>
}

export function markQueries(events: InspectEvent[], slowMs = SLOW_DEFAULT_MS): QueryMarks {
  const qs = events.filter((e) => e.type === 'query')
  const slow = new Set(qs.filter((e) => (e.ms ?? 0) >= slowMs))
  const exact = new Map<string, number>()
  const bySql = new Map<string, Set<string>>()
  const count = new Map<string, number>()
  for (const e of qs) {
    const k = sqlKey(e)
    const b = JSON.stringify(e.bindings ?? [])
    exact.set(`${k}|${b}`, (exact.get(`${k}|${b}`) ?? 0) + 1)
    if (!bySql.has(k)) bySql.set(k, new Set())
    bySql.get(k)!.add(b)
    count.set(k, (count.get(k) ?? 0) + 1)
  }
  const nPlusOne = new Map<string, number>()
  for (const [k, n] of count) if (n >= N_PLUS_ONE_MIN && (bySql.get(k)?.size ?? 0) > 1) nPlusOne.set(k, n)
  const dup = new Map<string, number>()
  for (const [k, n] of exact) {
    const sql = k.slice(0, k.lastIndexOf('|'))
    if (n > 1 && !nPlusOne.has(sql)) dup.set(sql, Math.max(dup.get(sql) ?? 0, n))
  }
  return { slow, dup, nPlusOne }
}

/** Penanda untuk satu query dalam batch. */
export function queryMark(m: QueryMarks, e: InspectEvent): { slow: boolean; dup: number; nPlusOne: number } {
  const k = sqlKey(e)
  return { slow: m.slow.has(e), dup: m.dup.get(k) ?? 0, nPlusOne: m.nPlusOne.get(k) ?? 0 }
}

/**
 * Saran N+1 dari SQL: `select * from customers where customers.id = ?` →
 * `with('customer')`. Tebakan dari nama tabel; null bila polanya tidak dikenali.
 */
export function eagerLoadHint(sql: string): string | null {
  const m = /from\s+[`"]?([a-z0-9_]+)[`"]?\s+where\s+[`"]?(?:[a-z0-9_]+[`"]?\.)?[`"]?([a-z0-9_]+)[`"]?\s*(?:=|in)/i.exec(sql)
  if (!m) return null
  const table = m[1].toLowerCase()
  const col = m[2].toLowerCase()
  if (col === 'id') {
    const one = table.endsWith('ies') ? `${table.slice(0, -3)}y` : table.endsWith('s') ? table.slice(0, -1) : table
    return `with('${one.replace(/_([a-z])/g, (_x, c: string) => c.toUpperCase())}')`
  }
  if (col.endsWith('_id')) {
    return `with('${table.replace(/_([a-z])/g, (_x, c: string) => c.toUpperCase())}')`
  }
  return null
}

export function batchMarks(b: InspectBatch, slowMs = SLOW_DEFAULT_MS): { slow: number; dup: number; nPlusOne: number } {
  const m = markQueries(b.events, slowMs)
  // dup dan nPlusOne = pengulangan terbanyak, seperti "dup ×2" dan "N+1 ×25" di daftar.
  return { slow: m.slow.size, dup: Math.max(0, ...m.dup.values()), nPlusOne: Math.max(0, ...m.nPlusOne.values()) }
}

export interface QueryRow {
  /** Query pertama dari kelompok. */
  e: InspectEvent
  count: number
  ms: number
  slow: boolean
  nPlusOne: boolean
  dup: boolean
}

/** Query untuk ditampilkan: N+1 dan duplikat digabung menjadi satu baris di tempat pertamanya. */
export function queryRows(events: InspectEvent[], marks: QueryMarks): QueryRow[] {
  const rows: QueryRow[] = []
  const byKey = new Map<string, QueryRow>()
  for (const e of events) {
    if (e.type !== 'query') continue
    const m = queryMark(marks, e)
    const key = m.nPlusOne ? sqlKey(e) : m.dup ? `${sqlKey(e)}|${JSON.stringify(e.bindings ?? [])}` : ''
    const seen = key ? byKey.get(key) : undefined
    if (seen) {
      seen.count++
      seen.ms += e.ms ?? 0
      seen.slow ||= m.slow
      continue
    }
    const row: QueryRow = { e, count: 1, ms: e.ms ?? 0, slow: m.slow, nPlusOne: m.nPlusOne > 0, dup: m.dup > 0 }
    rows.push(row)
    if (key) byKey.set(key, row)
  }
  return rows
}

/** Penanda sumbu waktu: lima angka bulat dari 0 sampai akhir request. */
export function axisTicks(totalMs: number): number[] {
  const raw = Math.max(1, totalMs) / 4
  const unit = 10 ** Math.floor(Math.log10(raw))
  const step = [1, 2, 2.5, 5, 10].map((n) => n * unit).find((n) => n >= raw * 0.8) ?? raw
  const out: number[] = []
  for (let t = 0; t <= totalMs + 0.001; t += step) out.push(Math.round(t * 100) / 100)
  return out
}

// NB3: timeline

export interface Segment {
  kind: 'request' | 'boot' | 'route' | 'query' | 'view' | 'mail' | 'job' | 'log' | 'exception' | 'response'
  label: string
  detail: string
  start: number
  ms: number
}

/** Waterfall satu request: boot (sampai route cocok), lalu event berurutan. */
export function timeline(b: InspectBatch): Segment[] {
  const out: Segment[] = []
  const route = b.events.find((e) => e.type === 'route')
  if (b.request?.uri) out.push({ kind: 'request', label: 'Request', detail: `${b.request.method ?? ''} ${b.request.uri}`.trim(), start: 0, ms: b.ms })
  if (route) out.push({ kind: 'boot', label: 'Boot', detail: 'framework, middleware', start: 0, ms: route.at })
  for (const e of b.events) {
    if (e.type === 'route') out.push({ kind: 'route', label: 'Controller', detail: e.action || e.name || '', start: e.at, ms: Math.max(0, b.ms - e.at) })
    else if (e.type === 'query') out.push({ kind: 'query', label: 'Query', detail: e.sql ?? '', start: Math.max(0, e.at - (e.ms ?? 0)), ms: e.ms ?? 0 })
    else if (e.type === 'mail') out.push({ kind: 'mail', label: 'Mail', detail: e.subject || '(no subject)', start: Math.max(0, e.at - (e.ms ?? 0)), ms: e.ms ?? 0 })
    else if (e.type === 'view') out.push({ kind: 'view', label: 'View', detail: e.name ?? '', start: e.at, ms: 0 })
    else if (e.type === 'job') out.push({ kind: 'job', label: 'Job', detail: e.name ?? '', start: Math.max(0, e.at - (e.ms ?? 0)), ms: e.ms ?? 0 })
    else if (e.type === 'log') out.push({ kind: 'log', label: 'Log', detail: e.message ?? '', start: e.at, ms: 0 })
    else if (e.type === 'exception') out.push({ kind: 'exception', label: 'Exception', detail: `${e.class}: ${e.message}`, start: e.at, ms: 0 })
  }
  if (b.status) out.push({ kind: 'response', label: 'Response', detail: String(b.status), start: b.ms, ms: 0 })
  return out
}

/** Catatan di bawah timeline bila satu bagian memakan setengah request atau lebih. */
export function timelineNote(b: InspectBatch): string | null {
  const mail = b.events.filter((e) => e.type === 'mail').reduce((s, e) => s + (e.ms ?? 0), 0)
  if (b.ms > 0 && mail >= b.ms / 2) return 'Mail took half the request or more: sending runs inline, not on the queue.'
  const q = b.events.filter((e) => e.type === 'query').reduce((s, e) => s + (e.ms ?? 0), 0)
  if (b.ms > 0 && q >= b.ms / 2) return 'Queries took half the request or more.'
  return null
}

// NB4: Copy as curl

function shq(s: string): string {
  return `'${s.replace(/'/g, `'\\''`)}'`
}

/** Perintah curl untuk request ini, ke localhost:port project. */
export function curlCommand(r: InspectRequest, port: number): string | null {
  if (!r.method || !r.uri) return null
  const parts = [`curl -X ${r.method} ${shq(`http://localhost:${port}${r.uri}`)}`]
  for (const [k, v] of Object.entries(r.headers ?? {})) {
    if (['host', 'content-length', 'cookie', 'x-kova-replay'].includes(k.toLowerCase())) continue
    parts.push(`-H ${shq(`${k}: ${v}`)}`)
  }
  const cookies = Object.entries(r.cookies ?? {}).map(([k, v]) => `${k}=${v}`)
  if (cookies.length) parts.push(`-b ${shq(cookies.join('; '))}`)
  if (r.body) parts.push(`--data-raw ${shq(r.body)}`)
  return parts.join(' \\\n  ')
}
