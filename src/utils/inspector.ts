// Fungsi murni untuk Inspector Laravel (batch dari src-tauri/src/dumps/inspector.php).

export interface InspectEvent {
  type: 'query' | 'job' | 'mail' | 'log' | 'exception'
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
}

export interface InspectBatch {
  id: string
  time: number
  ms: number
  request: { method?: string; uri?: string; job?: string; queue?: string | null } | null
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
