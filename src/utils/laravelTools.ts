// Laravel tools (BA N-D3, N-D4): tipe hasil backend dan fungsi murni untuk
// Route explorer dan Queue & Schedule.

export interface Failure {
  command: string
  exitCode: number | null
  message: string
  /** Relatif terhadap folder project. */
  file: string | null
  line: number | null
}

export interface Route {
  methods: string[]
  uri: string
  name: string | null
  domain: string | null
  action: string
  middleware: string[]
  package: boolean
}

export interface RoutesResult {
  unsupported: string | null
  failure: Failure | null
  routes: Route[]
  loadedAt: number
  cached: boolean
}

export interface FailedJob {
  id: string
  connection: string
  queue: string
  job: string
  failedAt: string
  exception: string | null
}

export interface QueueResult {
  unsupported: string | null
  failure: Failure | null
  connection: { name: string | null; source: string | null }
  jobs: FailedJob[]
  exceptions: boolean
  loadedAt: number
}

export interface Task {
  expression: string
  command: string
  name: string | null
  nextDue: string | null
}

export interface ScheduleResult {
  unsupported: string | null
  failure: Failure | null
  tasks: Task[]
  loadedAt: number
}

export interface RunResult {
  ok: boolean
  unsupported: boolean
  message: string
  output: string
}

export type MethodFilter = 'all' | 'GET' | 'POST' | 'PUT' | 'DELETE'

export interface RouteFilter {
  method: MethodFilter
  text: string
  middleware: string
  hidePackages: boolean
}

/** Cocok dengan filter: method (PUT mencakup PATCH), teks di URI, nama atau action, middleware persis. */
export function filterRoutes(routes: Route[], f: RouteFilter): Route[] {
  const q = f.text.trim().toLowerCase()
  return routes.filter((r) => {
    if (f.hidePackages && r.package) return false
    if (f.method !== 'all') {
      const want = f.method === 'PUT' ? ['PUT', 'PATCH'] : [f.method]
      if (!r.methods.some((m) => want.includes(m))) return false
    }
    if (f.middleware && !r.middleware.includes(f.middleware)) return false
    if (q) {
      const hay = `${r.uri} ${r.name ?? ''} ${r.action}`.toLowerCase()
      if (!q.split(/\s+/).every((w) => hay.includes(w))) return false
    }
    return true
  })
}

/** Semua middleware yang dipakai, urut abjad. */
export function middlewareList(routes: Route[]): string[] {
  return [...new Set(routes.flatMap((r) => r.middleware))].sort((a, b) => a.localeCompare(b))
}

/** `App\Http\Controllers\Api\InvoiceController@index` jadi `Api\InvoiceController@index`. */
export function shortAction(action: string): string {
  return action.replace(/^\\?App\\Http\\Controllers\\/, '')
}

/** Action yang menunjuk ke method kelas (bukan closure). */
export function hasController(action: string): boolean {
  return !!action && action !== 'Closure' && !action.includes('{closure}')
}

/** Nama parameter di URI: `/invoices/{invoice}/{line?}` jadi `[invoice, line?]`. */
export function uriParams(uri: string): string[] {
  return [...uri.matchAll(/\{([^}]+)\}/g)].map((m) => m[1])
}

/**
 * URI dengan nilai parameter. Parameter opsional yang kosong dibuang beserta
 * `/` di depannya; `null` bila parameter wajib belum diisi.
 */
export function fillUri(uri: string, values: Record<string, string>): string | null {
  let missing = false
  const out = uri.replace(/\/?\{([^}]+)\}/g, (whole, name: string) => {
    const optional = name.endsWith('?')
    const v = (values[name] ?? '').trim()
    if (!v) {
      if (!optional) missing = true
      return ''
    }
    return whole.replace(`{${name}}`, encodeURIComponent(v))
  })
  if (missing) return null
  return out || '/'
}

/** URL lokal route. Domain route dipakai bila ada (tanpa parameter domain). */
export function routeUrl(uri: string, port: number, domain: string | null): string {
  const host = domain && !domain.includes('{') ? domain : `localhost:${port}`
  return `http://${host}${uri.startsWith('/') ? uri : `/${uri}`}`
}

/** Route yang bisa dibuka di browser: ada GET. */
export function isGet(r: Route): boolean {
  return r.methods.includes('GET')
}

/** Jam:menit dari detik Unix. */
export function clock(t: number): string {
  return new Date(t * 1000).toLocaleTimeString([], { hour12: false, hour: '2-digit', minute: '2-digit' })
}

/** Nama kelas tanpa namespace. */
export function baseName(cls: string): string {
  return cls.split('\\').pop() ?? cls
}
