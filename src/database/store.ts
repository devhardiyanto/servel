// Keadaan jendela Kova Database: koneksi, status sambung, pohon objek,
// tab, kunci production, dialog, dan toast. Satu jendela = satu modul.
import { reactive } from 'vue'
import {
  type Filter, dbEnvTest, dbDeleteConnection, dbDuplicateConnection, asDbError, dbConnect, dbConnections, dbDisconnect, dbLock, dbLockState, dbSearchObjects, dbTestConnection, dbTree, dbUnlock,
  type Connection, type DatabaseTarget, type DbError, type LockState, type SshHost, type ObjectHit, type TableRef, type TestResult, type TreeNode,
} from './api'
import { hasObjectTree, inputFrom, isBrowsable } from './connections'
import { isConnectionError } from './errors'
import { isLocked, remainingMs } from './timing'
import { groupMysqlDatabases, isSystemDatabase, systemPath } from './mysqlTree'
import { invalidateCompletion } from './queryState'

export type LiveStatus = 'idle' | 'connecting' | 'connected' | 'error'
export interface Live { status: LiveStatus; serverVersion: string | null; error: DbError | null; test: TestResult | null; testing: boolean }

export type TabKind = 'findData' | 'welcome' | 'connection' | 'object' | 'table' | 'search' | 'query' | 'structure' | 'diagram' | 'settings' | 'redis' | 'mongo' | DatabaseTool
const databaseTools = {
  schemaDiff: 'Schema diff',
  dataCompare: 'Data compare',
  transfer: 'Data transfer',
  tabularImport: 'Import CSV / Excel',
  databaseDump: 'Database export',
} as const
export type DatabaseTool = keyof typeof databaseTools
export interface Tab {
  id: string
  kind: TabKind
  title: string
  connId: string | null
  /** Tab `object`: path node di pohon (database, schema, grup). */
  path?: string[]
  table?: TableRef
  foundText?: string
  foundFilters?: Filter[]
  embedded?: boolean
  toolSource?: DatabaseTarget
  toolTarget?: DatabaseTarget
  /** Kolom yang disorot saat tabel dibuka dari hasil cari kolom. */
  focusColumn?: string
  /** Buka dialog Export begitu tab tabel siap (dari menu tabel di sidebar). */
  openExport?: boolean
  queryText?: string
  queryDatabase?: string
  queryPath?: string
  queryLine?: number
  queryFirstLine?: number
  queryPartial?: boolean
  querySavedText?: string
  suggestedIndex?: { name: string; column: string }
}

export interface NodeState { loading: boolean; items: TreeNode[] | null; error: DbError | null }

export type FormSection = 'general' | 'ssl' | 'tunnel' | 'advanced'
export type Dialog =
  | { kind: 'new' }
  | { kind: 'env'; projectId?: string; existing?: Connection }
  | { kind: 'edit'; connId: string; section: FormSection }
  | { kind: 'import' }
  | { kind: 'unlock'; connId: string; resolve: (ok: boolean) => void }
  | { kind: 'confirm'; title: string; body: string; typeText: string | null; action: string; danger: boolean; resolve: (ok: boolean) => void }
  | { kind: 'shortcuts' }

export interface Toast { text: string; action?: { label: string; run: () => void } }

/** Aksi tab yang dipanggil pintasan global (Ctrl S, F5) dan menu. */
export interface TabCommands {
  save?: () => void
  runQuery?: () => void
  runSelection?: () => void
  runAll?: () => void
  formatQuery?: () => void
  explainQuery?: () => void
  previewQuery?: () => void
  toggleResults?: () => void
  running?: () => boolean
  dispose?: () => void
  discard?: () => void
  refresh?: () => void
  addRow?: () => void
  deleteRows?: () => void
  exportData?: () => void
  pending?: () => number
}

const WELCOME: Tab = { id: 'welcome', kind: 'welcome', title: 'Welcome', connId: null }

export const db = reactive({
  connections: [] as Connection[],
  loading: true,
  loadError: null as DbError | null,
  live: {} as Record<string, Live>,
  locks: {} as Record<string, LockState>,
  nodes: {} as Record<string, NodeState>,
  expanded: {} as Record<string, boolean>,
  tabs: [WELCOME] as Tab[],
  active: 'welcome',
  /** Node terpilih di sidebar (id node). */
  selected: null as string | null,
  dialog: null as Dialog | null,
  sshPrompt: null as { host: SshHost; answer: (ok: boolean) => void } | null,
  toast: null as Toast | null,
  now: Date.now(),
  /** Jumlah perubahan grid yang belum disimpan per tab (titik di tab). */
  pending: {} as Record<string, number>,
})

/** Tidak reaktif: fungsi, bukan data tampilan. */
export const tabCommands = new Map<string, TabCommands>()

// --- util -----------------------------------------------------------------

export function nodeId(connId: string, path: string[]): string {
  return [connId, ...path].join('\u0000')
}

export function connById(id: string | null | undefined): Connection | null {
  return (id && db.connections.find((c) => c.id === id)) || null
}

export function live(id: string): Live {
  return db.live[id] ?? { status: 'idle', serverVersion: null, error: null, test: null, testing: false }
}

function setLive(id: string, patch: Partial<Live>): void {
  db.live[id] = { ...live(id), ...patch }
}

export function activeTab(): Tab {
  return db.tabs.find((t) => t.id === db.active) ?? db.tabs[0] ?? WELCOME
}

/** Koneksi tab aktif, atau koneksi terpilih di sidebar. */
export function currentConn(): Connection | null {
  const t = activeTab()
  if (t.connId) return connById(t.connId)
  const sel = db.selected?.split('\u0000')[0]
  return connById(sel)
}

let toastTimer: ReturnType<typeof setTimeout> | null = null
export function toast(text: string, action?: Toast['action']): void {
  db.toast = { text, action }
  if (toastTimer) clearTimeout(toastTimer)
  toastTimer = setTimeout(() => { db.toast = null }, action ? 8000 : 4500)
}

export async function copyText(text: string, done = 'Copied.'): Promise<void> {
  try {
    await navigator.clipboard.writeText(text)
    toast(done)
  } catch {
    toast("Couldn't copy to the clipboard.")
  }
}

// --- koneksi ----------------------------------------------------------------

export async function loadConnections(): Promise<void> {
  db.loading = true
  try {
    db.connections = await dbConnections()
    db.loadError = null
  } catch (e) {
    db.loadError = asDbError(e)
  } finally {
    db.loading = false
  }
}

/** Ganti atau tambah koneksi setelah Save/Duplicate. */
export function upsertConnection(c: Connection): void {
  invalidateCompletion(c.id)
  const i = db.connections.findIndex((x) => x.id === c.id)
  if (i >= 0) db.connections.splice(i, 1, c)
  else db.connections.push(c)
}

// Modal terpisah agar form koneksi dan input rahasianya tetap terpasang.
export function confirmSshHost(host: SshHost): Promise<boolean> {
  if (db.sshPrompt) return Promise.resolve(false)
  return new Promise((resolve) => {
    db.sshPrompt = { host, answer(ok) { db.sshPrompt = null; resolve(ok) } }
  })
}

export async function connect(id: string): Promise<boolean> {
  const c = connById(id)
  if (!c) return false
  if (live(id).status === 'connected') return true
  setLive(id, { status: 'connecting', error: null, test: null })
  try {
    const info = await dbConnect(id).catch(async (error) => {
      const host = asDbError(error).sshHost
      if (!host || !await confirmSshHost(host)) throw error
      return dbConnect(id, host)
    })
    setLive(id, { status: 'connected', serverVersion: info.serverVersion, error: null })
    if (c.production) void refreshLock(id)
    if (hasObjectTree(c.kind)) void loadChildren(id, [], true)
    return true
  } catch (e) {
    const err = asDbError(e)
    setLive(id, { status: 'error', error: err })
    // Langkah mana yang gagal (SSH, forward, login): jalankan tes untuk rinciannya.
    if (!err.sshHost && isConnectionError(err.kind)) void diagnose(id)
    return false
  }
}

export async function diagnose(id: string): Promise<void> {
  const c = connById(id)
  if (!c) return
  setLive(id, { testing: true })
  try {
    const credentials = { password: null, tunnelSecret: null }
    const test = c.link ? await dbEnvTest(inputFrom(c), c.link, credentials) : await dbTestConnection(inputFrom(c), credentials)
    setLive(id, { test })
  } catch {
    // Tes gagal dijalankan: pesan error sambung tetap tampil.
  } finally {
    setLive(id, { testing: false })
  }
}

export async function disconnect(id: string): Promise<void> {
  invalidateCompletion(id)
  try {
    await dbDisconnect(id)
  } catch (e) {
    toast(asDbError(e).message)
  }
  setLive(id, { status: 'idle', error: null, test: null })
  for (const k of Object.keys(db.nodes)) if (k === id || k.startsWith(id + '\u0000')) delete db.nodes[k]
}

/** Pilih koneksi dari luar (event `kova-db-select`, `?conn=`): buka dan sambungkan. */
export async function selectConnection(id: string): Promise<void> {
  if (!connById(id)) await loadConnections()
  if (id.startsWith('project:')) {
    const projectId = id.slice('project:'.length)
    const linked = db.connections.find(c => c.link?.projectId === projectId)
    if (!linked) {
      db.dialog = { kind: 'env', projectId }
      return
    }
    id = linked.id
  }
  if (!connById(id)) {
    toast('That connection is no longer in Kova Database. Refresh the list.')
    return
  }
  db.selected = nodeId(id, [])
  db.expanded[nodeId(id, [])] = true
  openConnectionTab(id)
  await connect(id)
}

// --- pohon ------------------------------------------------------------------

export async function loadChildren(connId: string, path: string[], force = false): Promise<void> {
  const key = nodeId(connId, path)
  const cur = db.nodes[key]
  if (cur && !force && (cur.loading || cur.items)) return
  db.nodes[key] = { loading: true, items: cur?.items ?? null, error: null }
  try {
    const kind = connById(connId)?.kind
    const mysql = kind === 'mysql' || kind === 'mariadb'
    const system = mysql && path.length === 1 && path[0] === systemPath
    let items = await dbTree(connId, system ? [] : path)
    if (system) items = items.filter(isSystemDatabase)
    else if (mysql && !path.length) items = groupMysqlDatabases(items)
    db.nodes[key] = { loading: false, items, error: null }
  } catch (e) {
    db.nodes[key] = { loading: false, items: null, error: asDbError(e) }
  }
}

/** Muat ulang node yang sedang terbuka di koneksi ini (F5 di sidebar). */
export async function refreshConnection(connId: string): Promise<void> {
  const keys = Object.keys(db.nodes).filter((k) => k === connId || k.startsWith(connId + '\u0000'))
  await Promise.all(keys.map((k) => loadChildren(connId, k.split('\u0000').slice(1), true)))
}

/** Alamat tabel dari node pohon. Path: database, [schema,] grup, objek. */
export function tableRefFrom(node: TreeNode): TableRef {
  const p = node.path
  return { database: p[0] ?? '', schema: p.length >= 4 ? p[1] : null, name: node.name, kind: node.kind === 'view' ? 'view' : 'table' }
}

// --- tab --------------------------------------------------------------------

export function openTab(tab: Tab): void {
  const i = db.tabs.findIndex((t) => t.id === tab.id)
  if (i < 0) db.tabs.push(tab)
  else db.tabs.splice(i, 1, { ...db.tabs[i], ...tab })
  db.active = tab.id
}

export function openConnectionTab(connId: string): void {
  const c = connById(connId)
  if (c) openTab({ id: `c:${connId}`, kind: c.kind === 'redis' ? 'redis' : 'connection', title: c.name, connId })
}

export function openMongoCollection(connId: string, path: string[]): void {
  openTab({ id: `mongo:${nodeId(connId, path)}`, kind: 'mongo', title: path[1], connId, path })
}

export function openObjectTab(connId: string, path: string[], title: string): void {
  openTab({ id: `o:${nodeId(connId, path)}`, kind: 'object', title, connId, path })
}

export function tableTabId(connId: string, t: TableRef): string {
  return `t:${connId}\u0000${t.database}\u0000${t.schema ?? ''}\u0000${t.name}`
}

export function openTable(connId: string, table: TableRef, focusColumn?: string): void {
  openTab({ id: tableTabId(connId, table), kind: 'table', title: table.name, connId, table, focusColumn })
}

export function openStructure(connId: string, table: TableRef, suggestedIndex?: Tab['suggestedIndex']): void {
  openTab({ id: `structure:${tableTabId(connId,table)}`, kind: 'structure', title: `${table.name} · Structure`, connId, table, suggestedIndex })
}

let toolNumber = 0
export function openFoundRows(connId: string, table: TableRef, foundText: string, foundFilters: Filter[]): void {
  openTab({ id: 'found:' + ++toolNumber, kind: 'table', title: table.name, connId, table, foundText, foundFilters })
}

export function openFindData(connId = currentConn()?.id ?? null, database = ''): void {
  openTab({ id: 'find:' + ++toolNumber, kind: 'findData', title: 'Find data', connId, path: database ? [database] : [] })
}

export function openDatabaseTool(kind: DatabaseTool, source?: DatabaseTarget | null, target?: DatabaseTarget | null, table?: TableRef): void {
  openTab({ id: `db-tool:${++toolNumber}`, kind, title: databaseTools[kind], connId: null,
    toolSource: source ?? undefined, toolTarget: target ?? undefined, table })
}

export function openDatabaseSettings(): void {
  openTab({ id: 'db-settings', kind: 'settings', title: 'Settings', connId: null })
}

export function openDiagram(connId: string, database: string, table?: TableRef): void {
  openTab({ id: `erd:${nodeId(connId,[database])}`, kind: 'diagram', title: `${database} · ER diagram`, connId, path: [database], table })
}

let queryNumber = 0
export function openQueryTab(sql = '', connId = currentConn()?.id ?? null, database = '', path?: string, line?: number, firstLine?: number, partial = false): void {
  queryNumber += 1
  openTab({ id: `query:${queryNumber}`, kind: 'query', title: path?.split(/[\\/]/).pop() || `Query ${queryNumber}`,
    connId, queryText: sql, querySavedText: sql, queryDatabase: database, queryPath: path, queryLine: line, queryFirstLine: firstLine, queryPartial: partial })
}

export function openSearchTab(): void {
  openTab({ id: 'search', kind: 'search', title: 'Search', connId: null })
}

/** Tutup tab. Tab dengan perubahan grid meminta konfirmasi dulu. */
export async function closeTab(id: string): Promise<void> {
  if (tabCommands.get(id)?.running?.()) {
    toast('Wait for the current operation before closing this tab.')
    return
  }
  const query = db.tabs.find((t) => t.id === id)?.kind === 'query'
  const n = db.pending[id] ?? tabCommands.get(id)?.pending?.() ?? 0
  if (n > 0) {
    const ok = await confirm({
      title: query ? 'Discard unsaved SQL?' : `Discard ${n} unsaved change${n === 1 ? '' : 's'}?`,
      body: query ? 'Save this query to keep your changes.' : 'The edits in this tab were not saved to the database. Closing the tab throws them away.',
      action: 'Discard and close', danger: true,
    })
    if (!ok) return
  }
  const i = db.tabs.findIndex((t) => t.id === id)
  if (i < 0) return
  tabCommands.get(id)?.dispose?.()
  db.tabs.splice(i, 1)
  tabCommands.delete(id)
  delete db.pending[id]
  if (db.active === id) db.active = (db.tabs[i] ?? db.tabs[i - 1] ?? WELCOME).id
  if (!db.tabs.length) { db.tabs.push(WELCOME); db.active = WELCOME.id }
}

// --- dialog -----------------------------------------------------------------

export function confirm(o: { title: string; body: string; action: string; danger?: boolean; typeText?: string | null }): Promise<boolean> {
  return new Promise((resolve) => {
    db.dialog = { kind: 'confirm', title: o.title, body: o.body, action: o.action, danger: !!o.danger, typeText: o.typeText ?? null, resolve }
  })
}

export function closeDialog(): void {
  const d = db.dialog
  db.dialog = null
  if (d && (d.kind === 'confirm' || d.kind === 'unlock')) d.resolve(false)
}

function connectionBusy(id: string): boolean {
  const busy = db.tabs.some(t => t.connId === id && (db.pending[t.id] || tabCommands.get(t.id)?.pending?.() || tabCommands.get(t.id)?.running?.()))
  if (busy) toast('Finish running operations and save or discard your changes first.')
  return busy
}

export async function duplicate(c: Connection): Promise<void> {
  try {
    const copy = await dbDuplicateConnection(c.id)
    db.connections.push(copy)
    db.selected = nodeId(copy.id, [])
    editConnection(copy.id)
  } catch (e) {
    toast(`Couldn't duplicate ${c.name}: ${asDbError(e).message}`)
  }
}

export async function remove(c: Connection): Promise<void> {
  if (connectionBusy(c.id)) return
  const ok = await confirm({
    title: `Remove ${c.name}?`,
    body: c.link ? 'This removes the link from Kova. The env source and the database stay unchanged.' : 'The connection and its saved password are removed from Kova Database. The database itself is not touched.',
    action: 'Remove connection', danger: true,
  })
  if (!ok) return
  try {
    await dbDeleteConnection(c.id)
    for (const t of db.tabs.filter((t) => t.connId === c.id)) await closeTab(t.id)
    await loadConnections()
    toast(`Removed ${c.name}.`)
  } catch (e) {
    toast(`Couldn't remove ${c.name}: ${asDbError(e).message}`)
  }
}

export function editConnection(connId: string, section: FormSection = 'general'): void {
  const existing = connById(connId)
  if (existing?.link) {
    if (!connectionBusy(connId)) db.dialog = { kind: 'env', projectId: existing.link.projectId, existing }
  } else db.dialog = { kind: 'edit', connId, section }
}

// --- kunci production ---------------------------------------------------------

export async function refreshLock(id: string): Promise<void> {
  try {
    db.locks[id] = await dbLockState(id)
  } catch {
    // Backend belum mendukung: anggap terkunci bila production.
    const c = connById(id)
    if (c?.production) db.locks[id] = { production: true, unlockedUntil: null }
  }
}

export function lockOf(id: string | null | undefined): LockState | null {
  if (!id) return null
  const c = connById(id)
  return db.locks[id] ?? (c?.production ? { production: true, unlockedUntil: null } : null)
}

export function writesLocked(id: string | null | undefined): boolean {
  return isLocked(lockOf(id), db.now)
}

/** Buka dialog unlock; selesai true bila izin tulis aktif. */
export function requestUnlock(connId: string): Promise<boolean> {
  if (connId.startsWith('project-tab:')) {
    toast('Use Allow writes at the top of the project database tab.')
    return Promise.resolve(false)
  }
  return new Promise((resolve) => {
    db.dialog = { kind: 'unlock', connId, resolve }
  })
}

export async function unlock(connId: string, minutes: number): Promise<void> {
  db.locks[connId] = await dbUnlock(connId, minutes)
}

export async function lockNow(connId: string): Promise<void> {
  try {
    db.locks[connId] = await dbLock(connId)
  } catch (e) {
    toast(asDbError(e).message)
    db.locks[connId] = { production: true, unlockedUntil: null }
  }
}

/**
 * Jalankan aksi tulis. Bila backend menjawab `locked`, minta izin lewat
 * dialog unlock lalu coba sekali lagi. Error lain diteruskan.
 */
export async function withWriteLock<T>(connId: string, fn: () => Promise<T>): Promise<T | null> {
  try {
    return await fn()
  } catch (e) {
    const err = asDbError(e)
    if (err.kind !== 'locked') throw err
    if (!(await requestUnlock(connId))) return null
    return await fn()
  }
}

/** Detik berjalan untuk hitung mundur; kunci lokal ditandai habis tepat waktu. */
export function startClock(): () => void {
  const t = setInterval(() => {
    db.now = Date.now()
    for (const [id, l] of Object.entries(db.locks)) {
      if (l.unlockedUntil && remainingMs(l, db.now) <= 0) db.locks[id] = { ...l, unlockedUntil: null }
    }
  }, 1000)
  return () => clearInterval(t)
}

// --- cari objek ---------------------------------------------------------------

export interface SearchResult { connId: string; hit: ObjectHit }

/** Cari di semua koneksi yang tersambung. Koneksi yang gagal dilewati dan dihitung. */
export async function searchObjects(query: string): Promise<{ results: SearchResult[]; failed: string[]; searched: number }> {
  const ids = db.connections.filter((c) => live(c.id).status === 'connected' && isBrowsable(c.kind)).map((c) => c.id)
  const failed: string[] = []
  const all = await Promise.all(ids.map(async (id) => {
    try {
      return (await dbSearchObjects(id, query)).map((hit) => ({ connId: id, hit }))
    } catch {
      failed.push(id)
      return []
    }
  }))
  return { results: all.flat(), failed, searched: ids.length }
}

/** Buka node di sidebar: induknya dimuat dan dibuka, lalu node dipilih. */
export async function revealNode(connId: string, path: string[]): Promise<void> {
  db.expanded[nodeId(connId, [])] = true
  if (!(await connect(connId))) return
  for (let i = 0; i < path.length; i++) {
    const p = path.slice(0, i)
    await loadChildren(connId, p)
    if (i > 0) db.expanded[nodeId(connId, p)] = true
  }
  db.selected = nodeId(connId, path)
}
