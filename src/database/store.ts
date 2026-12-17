import {
  type Filter, type Sort, dbEnvTest, dbDeleteConnection, dbDuplicateConnection, asDbError, dbConnect,
  dbConnections, dbDisconnect, dbSearchObjects, dbTestConnection, dbTree, type Connection,
  type DatabaseTarget, type SshHost, type ObjectHit, type TableRef, type TreeNode,
} from './api'
import { hasObjectTree, inputFrom, isBrowsable } from './connections'
import { isConnectionError } from './errors'
import { groupMysqlDatabases, isSystemDatabase, systemPath } from './mysqlTree'
import { invalidateCompletion } from './queryState'
import {
  databaseTools, WELCOME, db, tabCommands, nodeId, connById, live, setLive, currentConn, toast,
  type Tab, type FormSection, type DatabaseTool,
} from './databaseState'
import { refreshLock } from './productionLocks'
import { pinTab, placeTab } from './tabPlacement'
import { findDefault } from './openFlow'

export * from './databaseState'
export * from './productionLocks'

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
  const kind = connById(id)?.kind
  if (!kind || !isBrowsable(kind)) {
    openConnectionTab(id)
    await connect(id)
  } else if (await connect(id)) await revealDefault(id)
  else openConnectionTab(id)
}

/** Koneksi SQL: buka pohon sampai Tables dan tampilkan ringkasan database (OT-02). */
export async function revealDefault(id: string): Promise<void> {
  const view = await findDefault(async (path) => {
    await loadChildren(id, path)
    return db.nodes[nodeId(id, path)]?.items ?? null
  }, connById(id)?.database || null)
  for (const p of view.expand) db.expanded[nodeId(id, p)] = true
  if (!view.overview) return
  db.selected = nodeId(id, view.overview.path)
  openObjectTab(id, view.overview.path, view.overview.name)
}

// --- pohon ------------------------------------------------------------------

const inflight = new Map<string, Promise<void>>()

/** Muat anak node. Pemanggil kedua selagi memuat menunggu hasil yang sama. */
export function loadChildren(connId: string, path: string[], force = false): Promise<void> {
  const key = nodeId(connId, path)
  const cur = db.nodes[key]
  const running = inflight.get(key)
  if (running && !force) return running
  if (cur && !force && cur.items) return Promise.resolve()
  const p = fetchChildren(connId, path, key).finally(() => { if (inflight.get(key) === p) inflight.delete(key) })
  inflight.set(key, p)
  return p
}

async function fetchChildren(connId: string, path: string[], key: string): Promise<void> {
  const cur = db.nodes[key]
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

/** Tab tanpa perubahan atau operasi berjalan boleh diganti tab pratinjau. */
function replaceable(id: string): boolean {
  const cmd = tabCommands.get(id)
  return !(db.pending[id] || cmd?.pending?.() || cmd?.running?.())
}

export function openTab(tab: Tab): void {
  const r = placeTab(db.tabs, tab, replaceable)
  db.tabs.splice(0, db.tabs.length, ...r.tabs)
  db.active = r.active
  if (r.replaced) {
    tabCommands.get(r.replaced)?.dispose?.()
    tabCommands.delete(r.replaced)
    delete db.pending[r.replaced]
    delete db.rowCounts[r.replaced]
  }
}

/** Jadikan tab pratinjau tetap (dobel klik judul, edit data). */
export function pinTabById(id: string): void {
  pinTab(db.tabs, id)
}

export function openConnectionTab(connId: string): void {
  const c = connById(connId)
  if (c) openTab({ id: `c:${connId}`, kind: c.kind === 'redis' ? 'redis' : 'connection', title: c.name, connId })
}

/** Database Redis bernomor; backend memakai sesi turunan `<id>#db<N>`. */
export function openRedisDatabase(connId: string, index: string): void {
  const c = connById(connId)
  if (c) openTab({ id: `c:${connId}#db${index}`, kind: 'redis', title: `${c.name} · db${index}`, connId, redisDb: index })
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

/** `preview`: klik tunggal di pohon (OT-03); tab diganti oleh pratinjau berikutnya. */
export function openTable(connId: string, table: TableRef, focusColumn?: string, preview = false): void {
  openTab({ id: tableTabId(connId, table), kind: 'table', title: table.name, connId, table, focusColumn, preview })
}

export function openStructure(connId: string, table: TableRef, suggestedIndex?: Tab['suggestedIndex']): void {
  openTab({ id: `structure:${tableTabId(connId,table)}`, kind: 'structure', title: `${table.name} · Structure`, connId, table, suggestedIndex })
}

let toolNumber = 0
export function openFoundRows(connId: string, table: TableRef, foundText: string, foundFilters: Filter[], foundSorts?: Sort[]): void {
  openTab({ id: 'found:' + ++toolNumber, kind: 'table', title: table.name, connId, table, foundText, foundFilters, foundSorts })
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
  delete db.rowCounts[id]
  delete db.queryCursor[id]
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
