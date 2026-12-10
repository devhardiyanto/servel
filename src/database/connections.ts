// Logika murni daftar koneksi (KD-C1–C6): katalog tipe, pengelompokan
// sidebar, warna, URL tempel/salin. Tanpa import runtime supaya mudah diuji.
import type { Connection, ConnectionInput, DbKind } from './api'

export type TypeCategory = 'relational' | 'keyValue' | 'document' | 'analytical'

export interface DbType {
  /** `null` untuk tipe yang belum didukung backend. */
  kind: DbKind | null
  id: string
  label: string
  initials: string
  category: TypeCategory
  /** Teks kecil di kartu: `Kova service`, `file .sqlite / .db`, `host:1433`. */
  hint: string
  /** Bisa dipilih di milestone ini. */
  available: boolean
  defaultPort: number | null
}

export const DB_TYPES: DbType[] = [
  { kind: 'mysql', id: 'mysql', label: 'MySQL', initials: 'My', category: 'relational', hint: 'Kova service', available: true, defaultPort: 3306 },
  { kind: 'mariadb', id: 'mariadb', label: 'MariaDB', initials: 'Ma', category: 'relational', hint: 'Kova service', available: true, defaultPort: 3306 },
  { kind: 'postgres', id: 'postgres', label: 'PostgreSQL', initials: 'Pg', category: 'relational', hint: 'Kova service', available: true, defaultPort: 5432 },
  { kind: 'sqlite', id: 'sqlite', label: 'SQLite', initials: 'SL', category: 'relational', hint: 'file .sqlite / .db', available: true, defaultPort: null },
  { kind: null, id: 'sqlserver', label: 'SQL Server', initials: 'MS', category: 'relational', hint: 'later', available: false, defaultPort: 1433 },
  { kind: 'redis', id: 'redis', label: 'Redis', initials: 'Rd', category: 'keyValue', hint: 'host:6379', available: true, defaultPort: 6379 },
  { kind: 'mongodb', id: 'mongodb', label: 'MongoDB', initials: 'Mg', category: 'document', hint: 'host:27017', available: true, defaultPort: 27017 },
  { kind: null, id: 'duckdb', label: 'DuckDB', initials: 'Dk', category: 'analytical', hint: 'later', available: false, defaultPort: null },
  { kind: null, id: 'clickhouse', label: 'ClickHouse', initials: 'CH', category: 'analytical', hint: 'later', available: false, defaultPort: 8123 },
]

export const CATEGORIES: { id: TypeCategory | 'all'; label: string }[] = [
  { id: 'all', label: 'All' },
  { id: 'relational', label: 'Relational' },
  { id: 'keyValue', label: 'Key-value' },
  { id: 'document', label: 'Document' },
  { id: 'analytical', label: 'Analytical' },
]

/** Tipe yang tampil untuk kategori dan teks cari. Pencarian lintas kategori. */
export function filterTypes(category: TypeCategory | 'all', query: string, types: DbType[] = DB_TYPES): DbType[] {
  const q = query.trim().toLowerCase()
  if (q) return types.filter((t) => t.label.toLowerCase().includes(q) || t.id.includes(q))
  return category === 'all' ? types : types.filter((t) => t.category === category)
}

export function typeFor(kind: DbKind): DbType {
  return DB_TYPES.find((t) => t.kind === kind) ?? DB_TYPES[0]
}

/** Nama tipe untuk teks: `PostgreSQL`, `MySQL`. */
export function kindLabel(kind: DbKind): string {
  return typeFor(kind).label
}

/** Tipe yang bisa dijelajahi (tabel dan grid) di milestone ini. */
export function isBrowsable(kind: DbKind): boolean {
  return kind === 'mysql' || kind === 'mariadb' || kind === 'postgres' || kind === 'sqlite'
}

export function hasObjectTree(kind: DbKind): boolean {
  return isBrowsable(kind) || kind === 'mongodb'
}

export const COLORS = ['green', 'blue', 'violet', 'amber', 'red', 'grey'] as const
export type ColorName = typeof COLORS[number]

const COLOR_VAR: Record<ColorName, string> = {
  green: 'var(--green)',
  blue: 'var(--src-postgres)',
  violet: 'var(--src-mailpit)',
  amber: 'var(--amber)',
  red: 'var(--red)',
  grey: 'var(--faint)',
}

/** Nilai CSS warna penanda. Tanpa warna: dipilih stabil dari id, tidak pernah merah. */
export function colorCss(color: string | null, id: string): string {
  if (color && color in COLOR_VAR) return COLOR_VAR[color as ColorName]
  if (color && /^#[0-9a-f]{3,8}$/i.test(color)) return color
  const calm: ColorName[] = ['green', 'blue', 'violet', 'amber', 'grey']
  let h = 0
  for (const ch of id) h = (h * 31 + ch.charCodeAt(0)) >>> 0
  return COLOR_VAR[calm[h % calm.length]]
}

export function isLocalHost(host: string): boolean {
  const h = host.trim().toLowerCase()
  return h === '' || h === 'localhost' || h === '127.0.0.1' || h === '::1' || h === '[::1]' || h.endsWith('.localhost') || h.endsWith('.test')
}

/** Koneksi ke host lain (bukan mesin ini). SQLite selalu lokal. */
export function isRemote(c: Pick<Connection, 'kind' | 'host' | 'tunnel'>): boolean {
  if (c.kind === 'sqlite') return false
  return !!c.tunnel || !isLocalHost(c.host)
}

/** `127.0.0.1:3306`, atau path untuk SQLite. */
export function address(c: Pick<Connection, 'kind' | 'host' | 'port' | 'database'>): string {
  if (c.kind === 'sqlite') return c.database
  return c.port ? `${c.host}:${c.port}` : c.host
}

export interface ConnGroup { id: string; label: string; hint: string; items: Connection[] }

const byName = (a: Connection, b: Connection) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base', numeric: true })

/** Urutan env project: `.env` (Default) dulu, lalu nama env. */
function envRank(c: Connection): string {
  const f = c.envFile ?? '.env'
  return f === '.env' ? '' : f
}

/**
 * Kelompok sidebar: `Kova projects` (dari .env) dulu, lalu grup bernama,
 * lalu `Saved`, lalu `Imported`. Grup kosong tidak ditampilkan.
 */
export function groupConnections(list: Connection[]): ConnGroup[] {
  const projects = list.filter((c) => c.source === 'project').sort((a, b) =>
    (a.projectName ?? a.name).localeCompare(b.projectName ?? b.name, undefined, { sensitivity: 'base' }) || envRank(a).localeCompare(envRank(b)) || byName(a, b))
  const named = new Map<string, Connection[]>()
  const saved: Connection[] = []
  const imported: Connection[] = []
  for (const c of list) {
    if (c.source === 'project') continue
    const g = c.group?.trim()
    if (g && g !== 'Saved' && g !== 'Imported' && g !== 'Kova projects') {
      if (!named.has(g)) named.set(g, [])
      named.get(g)!.push(c)
    } else if (g === 'Imported' || (!g && c.source === 'import')) imported.push(c)
    else saved.push(c)
  }
  const out: ConnGroup[] = []
  if (projects.length) out.push({ id: 'projects', label: 'Kova projects', hint: 'from .env', items: projects })
  for (const g of [...named.keys()].sort((a, b) => a.localeCompare(b, undefined, { sensitivity: 'base' }))) {
    const items = named.get(g)!.sort(byName)
    out.push({ id: `g:${g}`, label: g, hint: String(items.length), items })
  }
  if (saved.length) out.push({ id: 'saved', label: 'Saved', hint: String(saved.length), items: saved.sort(byName) })
  if (imported.length) out.push({ id: 'imported', label: 'Imported', hint: String(imported.length), items: imported.sort(byName) })
  return out
}

/** Koneksi yang terakhir dipakai, terbaru dulu (kartu Recent di Welcome). */
export function recentConnections(list: Connection[], max = 5): Connection[] {
  return list.filter((c) => c.lastUsed).sort((a, b) => (b.lastUsed ?? 0) - (a.lastUsed ?? 0)).slice(0, max)
}

export function matchesConnection(c: Connection, query: string): boolean {
  const q = query.trim().toLowerCase()
  if (!q) return true
  return [c.name, c.host, c.database, c.projectName ?? '', c.user].some((s) => s.toLowerCase().includes(q))
}

/** Grup yang bisa dipilih di form (selain Kova projects yang otomatis). */
export function groupNames(list: Connection[]): string[] {
  const set = new Set<string>(['Saved'])
  for (const c of list) if (c.source !== 'project' && c.group?.trim()) set.add(c.group.trim())
  return [...set].sort((a, b) => (a === 'Saved' ? -1 : b === 'Saved' ? 1 : a.localeCompare(b)))
}

// --- URL ---------------------------------------------------------------

const SCHEMES: Record<string, DbKind> = {
  mysql: 'mysql', mariadb: 'mariadb', postgres: 'postgres', postgresql: 'postgres', pgsql: 'postgres',
  sqlite: 'sqlite', sqlite3: 'sqlite', redis: 'redis', mongodb: 'mongodb', 'mongodb+srv': 'mongodb',
}

export interface ParsedUrl {
  kind: DbKind
  host: string
  port: number | null
  user: string
  password: string | null
  database: string
}

/** Baca URL koneksi (`postgres://user:pass@host:5432/db`). `null` bila bukan URL yang dikenal. */
export function parseConnectionUrl(text: string): ParsedUrl | null {
  const s = text.trim()
  const m = /^([a-z0-9+]+):(.*)$/i.exec(s)
  if (!m) return null
  const kind = SCHEMES[m[1].toLowerCase()]
  if (!kind) return null
  let rest = m[2]
  if (kind === 'sqlite') {
    // sqlite:///abs/path, sqlite://C:/path, sqlite:relative.db
    rest = rest.replace(/^\/\/(?=\/|[A-Za-z]:)/, '')
    if (!rest) return null
    return { kind, host: '', port: null, user: '', password: null, database: decodeURIComponent(rest) }
  }
  if (!rest.startsWith('//')) return null
  rest = rest.slice(2)
  const q = rest.search(/[?#]/)
  if (q >= 0) rest = rest.slice(0, q)
  const slash = rest.indexOf('/')
  const authority = slash >= 0 ? rest.slice(0, slash) : rest
  const database = slash >= 0 ? decodeURIComponent(rest.slice(slash + 1)) : ''
  const at = authority.lastIndexOf('@')
  const cred = at >= 0 ? authority.slice(0, at) : ''
  const hostPort = at >= 0 ? authority.slice(at + 1) : authority
  let user = ''
  let password: string | null = null
  if (cred) {
    const c = cred.indexOf(':')
    user = decodeURIComponent(c >= 0 ? cred.slice(0, c) : cred)
    password = c >= 0 ? decodeURIComponent(cred.slice(c + 1)) : null
  }
  let host = hostPort
  let port: number | null = null
  const pm = /^(.*):(\d+)$/.exec(hostPort)
  if (pm && !hostPort.endsWith(']')) {
    host = pm[1]
    port = Number(pm[2])
  }
  if (!host) return null
  return { kind, host, port, user, password, database }
}

/** URL tanpa password, untuk Copy as URL. */
export function connectionUrl(c: Pick<Connection, 'kind' | 'host' | 'port' | 'user' | 'database'>): string {
  if (c.kind === 'sqlite') return `sqlite://${c.database.startsWith('/') ? '' : '/'}${c.database.replace(/\\/g, '/')}`
  const scheme = c.kind === 'postgres' ? 'postgres' : c.kind
  const user = c.user ? `${encodeURIComponent(c.user)}@` : ''
  const port = c.port ? `:${c.port}` : ''
  const db = c.database ? `/${encodeURIComponent(c.database)}` : ''
  return `${scheme}://${user}${c.host}${port}${db}`
}

/** Isi form dari koneksi tersimpan (untuk Edit, Test ulang). */
export function inputFrom(c: Connection): ConnectionInput {
  return {
    id: c.id, name: c.name, kind: c.kind, host: c.host, port: c.port, user: c.user, database: c.database,
    production: c.production, color: c.color, group: c.group, tunnel: c.tunnel ? { ...c.tunnel } : null, tls: c.tls,
  }
}

export function blankInput(kind: DbKind): ConnectionInput {
  const t = typeFor(kind)
  return {
    id: null, name: '', kind, host: kind === 'sqlite' ? '' : '127.0.0.1', port: t.defaultPort, user: kind === 'postgres' ? 'postgres' : kind === 'sqlite' ? '' : 'root',
    database: '', production: false, color: null, group: 'Saved', tunnel: null, tls: 'prefer',
  }
}

/** Pesan validasi form, atau null bila bisa disimpan. */
export function validateInput(i: ConnectionInput): string | null {
  if (!i.name.trim()) return 'Give the connection a name.'
  if (i.kind === 'sqlite') return i.database.trim() ? null : 'Choose the database file.'
  if (!i.host.trim()) return 'Enter the host.'
  if (i.port !== null && (!Number.isInteger(i.port) || i.port < 1 || i.port > 65535)) return 'Port must be a number from 1 to 65535.'
  if (i.tunnel) {
    if (!i.tunnel.host.trim()) return 'Enter the SSH host, or turn off the tunnel.'
    if (!i.tunnel.user.trim()) return 'Enter the SSH user.'
    if (i.tunnel.auth === 'key' && !i.tunnel.keyPath?.trim()) return 'Choose the private key file.'
  }
  return null
}
