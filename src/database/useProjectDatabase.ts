import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { registerDatabaseGuard } from '@/composables/useUnsavedGuard'
import { type Project } from '@/types/mise'
import {
  dbConnections, type Connection, asDbError, dbDatabaseTables, dbLock, dbProjectDatabaseClose,
  dbProjectDatabaseExplain, dbProjectDatabaseModel, dbProjectDatabasePrepare,
  dbProjectDatabaseUnlock, dbProjectDatabaseWindow, dbProjectQueryDraft, dbQueryHistory, dbTree,
  type PlanNode, type ProjectDatabase, type QueryHistoryEntry, type QueryPlan, type TableRef,
  type TreeNode,
} from '@/database/api'
import { errorMessage, tableId } from '@/database/databaseTools'
import { closeDialog, confirm, connect, db, refreshLock, tabCommands, toast, writesLocked, type Tab } from '@/database/store'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import TableTab from '@/database/components/TableTab.vue'
import QueryTab from '@/database/components/QueryTab.vue'
import StructureTab from '@/database/components/StructureTab.vue'
import RedisTab from '@/database/components/RedisTab.vue'
import MongoTab from '@/database/components/MongoTab.vue'
import { chord } from '@/editor/keys'
import { shortcutKey } from '@/database/databaseShortcuts'
import { loadQueryPreferences, queryPreferences } from '@/database/queryState'
import { indexCandidate } from '@/database/queryIndex'
import { projectExplain } from '@/database/projectExplain'

export function useProjectDatabase(props: { project: Project }) {
  const links = shallowRef<Connection[]>([])
  const connectionId = ref('')
  const adding = ref(false)
  let stopLinks: UnlistenFn | undefined
  async function listLinks() {
    const projectId = props.project.id
    const all = await dbConnections()
    if (projectId === props.project.id && !closed) links.value = all.filter(c => c.link?.projectId === projectId || (c.source === 'saved' && c.projectId === projectId))
  }
  const editing = ref<Connection>()
  const selectedLink = computed(() => links.value.find(entry => entry.id === connectionId.value))
  async function linked(c: Connection, andConnect: boolean) {
    adding.value = false
    editing.value = undefined
    await switchTarget(c.id, andConnect)
  }
  const profile = shallowRef<ProjectDatabase | null>(null)
  const connection = computed(() => profile.value?.connection)
  const database = computed(() => connection.value?.kind === 'sqlite' ? 'main' : connection.value?.database ?? '')
  const locked = computed(() => !!profile.value?.guarded && (!connection.value || !db.locks[connection.value.id]?.unlockedUntil || writesLocked(connection.value.id)))
  const tables = ref<TableRef[]>([])
  const collections = ref<TreeNode[]>([])
  const picked = ref('')
  const collection = ref('')
  const table = computed(() => tables.value.find((item) => tableId(item) === picked.value))
  const model = ref<string | null>(null)
  const loading = ref(false)
  const awaitingConnection = ref(false)
  const history = ref<QueryHistoryEntry[] | null>(null)
  let draftTimer: ReturnType<typeof setTimeout> | undefined
  let draftPending: { projectId: string; connectionId: string; sql: string } | undefined
  let draftWrite: Promise<unknown> = Promise.resolve()

  function flushDraft(): Promise<unknown> {
    if (draftTimer) clearTimeout(draftTimer)
    const pending = draftPending
    draftPending = undefined
    if (pending) draftWrite = draftWrite.catch(() => {}).then(() => dbProjectQueryDraft(pending.projectId, pending.connectionId, pending.sql)).catch((cause) => {
      if (!closed) unlockError.value = asDbError(cause).message
    })
    return draftWrite
  }
  function saveDraft(sql: string): void {
    draftPending = { projectId: props.project.id, connectionId: connectionId.value, sql }
    if (draftTimer) clearTimeout(draftTimer)
    draftTimer = setTimeout(() => { void flushDraft() }, 300)
  }
  async function loadHistory(): Promise<void> {
    if (!profile.value?.historyId) return
    try { history.value = await dbQueryHistory(profile.value.historyId) }
    catch (cause) { unlockError.value = asDbError(cause).message }
  }
  const error = ref('')
  const switching = ref(false)
  const unlockedDialog = ref(false)
  const confirmation = ref('')
  const unlockError = ref('')
  const section = ref<'data' | 'query' | 'structure' | 'plan'>('data')
  const customQuery = ref('')
  const plan = ref<QueryPlan | null>(null)
  const planSql = ref('')
  const suggestedIndex = shallowRef<Tab['suggestedIndex']>()
  function planIndex(node: PlanNode) {
    const hint = indexCandidate(node, planSql.value)
    if (!hint) return null
    const target = tables.value.find((item) => item.kind === 'table' && item.name === hint.table &&
      (!hint.schema || hint.schema === item.schema || hint.schema === item.database))
    return target && { target, name: hint.name, column: hint.column }
  }
  function openIndex(node: PlanNode): void {
    const hint = planIndex(node)
    if (!hint) return
    picked.value = tableId(hint.target)
    suggestedIndex.value = { name: hint.name, column: hint.column }
    section.value = 'structure'
  }
  const planError = ref('')
  const planLoading = ref(false)
  const explainRequest = computed(() => projectExplain.value?.projectId === props.project.id ? projectExplain.value : null)
  let generation = 0
  let explainGeneration = 0
  let closed = false

  function dispose(id: string): void {
    for (const key of tabCommands.keys()) {
      if (!key.startsWith(id + '/')) continue
      tabCommands.get(key)?.dispose?.()
      tabCommands.delete(key)
      delete db.pending[key]
    }
    db.connections = db.connections.filter((conn) => conn.id !== id)
    delete db.live[id]
    delete db.locks[id]
    for (const key of Object.keys(db.nodes)) if (key === id || key.startsWith(id + '\u0000')) delete db.nodes[key]
    void dbProjectDatabaseClose(id).catch(() => {})
  }

  function invalidate(): void {
    void flushDraft()
    generation++
    explainGeneration++
    awaitingConnection.value = false
    history.value = null
    unlockedDialog.value = false
    closeDialog()
    if (connection.value) dispose(connection.value.id)
    profile.value = null
    tables.value = []
    collections.value = []
    picked.value = ''
    collection.value = ''
    customQuery.value = ''
    plan.value = null
    planError.value = ''
    planLoading.value = false
  }

  async function connectTarget(): Promise<void> {
    const conn = connection.value
    if (!conn) return
    const token = generation
    awaitingConnection.value = false
    loading.value = true
    error.value = ''
    if (!db.connections.some((item) => item.id === conn.id)) db.connections = [...db.connections, conn]
    try {
      if (!(await connect(conn.id))) {
        if (token === generation) error.value = db.live[conn.id]?.error?.message ?? 'Could not open this connection.'
        return
      }
      if (closed || token !== generation) { dispose(conn.id); return }
      if (conn.kind === 'mongodb') {
        const dbName = conn.database || (await dbTree(conn.id, []))[0]?.name || ''
        const items = dbName ? await dbTree(conn.id, [dbName]) : []
        if (token === generation) { collections.value = items; collection.value = items[0]?.name ?? '' }
      } else if (conn.kind !== 'redis') {
        const [entries, draft] = await Promise.all([
          dbDatabaseTables({ connectionId: conn.id, database: database.value }, true),
          flushDraft().then(() => dbProjectQueryDraft(props.project.id, connectionId.value)).catch(() => ''),
        ])
        if (token === generation) {
          tables.value = entries
          picked.value = entries.length ? tableId(entries[0]) : ''
          customQuery.value = draft ?? ''
        }
      }
    } catch (cause) {
      if (token === generation) error.value = errorMessage(asDbError(cause))
    } finally {
      if (token === generation) {
        loading.value = false
        if (explainRequest.value && !error.value && connection.value) void runExplain()
      }
    }
  }

  async function prepare(review = false): Promise<void> {
    invalidate()
    const token = generation
    error.value = ''
    loading.value = true
    try {
      await listLinks()
      if (token !== generation || closed) return
      if (!links.value.some(c => c.id === connectionId.value)) connectionId.value = links.value[0]?.id ?? ''
      if (!connectionId.value) return
      const result = await dbProjectDatabasePrepare(props.project.id, connectionId.value)
      if (token !== generation || closed) { if (result.connection) dispose(result.connection.id); return }
      profile.value = result
      if (!result.connection) return
      if (review || result.remote) awaitingConnection.value = true
      else await connectTarget()
    } catch (cause) {
      if (token === generation) error.value = errorMessage(asDbError(cause))
    } finally {
      if (token === generation) loading.value = false
    }
  }

  const loadedStore = computed(() => connection.value?.kind === 'redis' ? 'redis' : connection.value?.kind === 'mongodb' ? 'mongodb' : 'sql')
  const entityKey = computed(() => section.value === 'query' ? 'query' : `${section.value}/${picked.value}`)
  const selectedNode = computed(() => collections.value.find((item) => item.name === collection.value))
  const component = computed(() => {
    if (!connection.value || loading.value || awaitingConnection.value || error.value) return null
    if (connection.value.kind === 'redis') return RedisTab
    if (connection.value.kind === 'mongodb') return selectedNode.value ? MongoTab : null
    if (section.value === 'query') return QueryTab
    if (section.value === 'plan' || !table.value) return null
    return section.value === 'structure' ? StructureTab : TableTab
  })
  const active = computed<Tab | null>(() => {
    const conn = connection.value
    if (!conn || !component.value) return null
    if (conn.kind === 'redis') return { id: `${conn.id}/redis`, kind: 'redis', title: 'Redis', connId: conn.id }
    if (conn.kind === 'mongodb') return { id: `${conn.id}/mongo/${collection.value}`, kind: 'mongo',
      title: collection.value, connId: conn.id, path: selectedNode.value?.path }
    const id = `${conn.id}/${entityKey.value}`
    if (section.value === 'query') return { id, kind: 'query', title: 'Query', connId: conn.id, embedded: true,
      queryDatabase: database.value, queryText: customQuery.value, querySavedText: customQuery.value }
    return { id, kind: section.value === 'structure' ? 'structure' : 'table', title: table.value?.name ?? '', connId: conn.id,
      table: table.value, embedded: true, suggestedIndex: suggestedIndex.value }
  })
  const queryRevision = ref(0)
  const childKey = computed(() => active.value?.kind === 'query' ? active.value.id + '/' + queryRevision.value : active.value?.id)

  async function askSwitch(): Promise<boolean> {
    if (adding.value || db.dialog || unlockedDialog.value || closed) return false
    const id = connection.value?.id
    if (!id) return true
    const commands = [...tabCommands].filter(([key]) => key.startsWith(id + '/')).map(([, value]) => value)
    if (commands.some((value) => value.running?.())) {
      toast('Wait for the current operation before leaving the database.')
      return false
    }
    if (Object.entries(db.pending).some(([key, n]) => key.startsWith(id + '/') && n > 0)
      || commands.some((value) => (value.pending?.() ?? 0) > 0)) {
      return confirm({
        title: 'Discard unsaved changes?',
        body: 'Leaving this connection will discard pending database edits.',
        action: 'Discard and switch', danger: true,
      })
    }
    return true
  }

  registerDatabaseGuard(askSwitch)

  async function switchTarget(nextId: string, andConnect = false): Promise<void> {
    switching.value = true
    try {
      if (!(await askSwitch())) return
      void flushDraft()
      connectionId.value = nextId
      section.value = 'data'
      await prepare(true)
      if (andConnect && awaitingConnection.value && connection.value) await connectTarget()
    } finally { switching.value = false }
  }

  async function unlock(): Promise<void> {
    const id = connection.value?.id
    if (!id) return
    unlockError.value = ''
    try {
      await dbProjectDatabaseUnlock(id, confirmation.value)
      await refreshLock(id)
      unlockedDialog.value = false
    } catch (cause) { unlockError.value = asDbError(cause).message }
  }

  async function lockWrites(): Promise<void> {
    const id = connection.value?.id
    if (!id) return
    try { db.locks[id] = await dbLock(id) }
    catch (cause) { unlockError.value = asDbError(cause).message }
  }

  async function openDatabase(): Promise<void> {
    if (!connection.value) return
    try { await dbProjectDatabaseWindow(connection.value.id) }
    catch (cause) { error.value = errorMessage(asDbError(cause)) }
  }

  function useSql(sql: string): void {
    customQuery.value = sql
    queryRevision.value++
    saveDraft(sql)
    section.value = 'query'
  }

  async function runExplain(): Promise<void> {
    const request = explainRequest.value
    const conn = connection.value
    if (!request || !conn) return
    section.value = 'plan'
    if (conn.kind === 'redis' || conn.kind === 'mongodb') { planError.value = 'Select a SQL store to explain this statement.'; return }
    const token = ++explainGeneration
    planLoading.value = true
    planError.value = ''
    try {
      const result = await dbProjectDatabaseExplain(conn.id, database.value, request.sql, request.bindings)
      if (token === explainGeneration) { plan.value = result; planSql.value = request.sql; projectExplain.value = null }
    } catch (cause) {
      if (token === explainGeneration) planError.value = errorMessage(asDbError(cause))
    } finally { if (token === explainGeneration) planLoading.value = false }
  }

  function shortcuts(event: KeyboardEvent): void {
    if (adding.value || unlockedDialog.value || db.dialog) return
    const current = active.value
    const commands = current && tabCommands.get(current.id)
    if (!commands) return
    const key = chord(event)
    const bindings = queryPreferences.value.shortcuts
    const action = current.kind === 'query' && key === shortcutKey('run', bindings) ? commands.runQuery
      : current.kind === 'query' && key === shortcutKey('selection', bindings) ? commands.runSelection
      : key === 'F5' ? commands.refresh
      : key === 'Ctrl+S' ? commands.save : undefined
    if (action) { event.preventDefault(); event.stopPropagation(); action() }
  }

  watch(section, (view) => { if (view !== 'structure') suggestedIndex.value = undefined })
  watch(explainRequest, (value) => { if (value && !loading.value && !awaitingConnection.value) void runExplain() })
  watch(table, async (item, _, onCleanup) => {
    model.value = null
    if (!item) return
    let current = true
    onCleanup(() => { current = false })
    const found = await dbProjectDatabaseModel(props.project.id, item.name).catch(() => null)
    if (current) model.value = found
  })
  watch(() => props.project.id, () => {
    adding.value = false
    connectionId.value = ''
    links.value = []
    section.value = 'data'
    void prepare()
  }, { immediate: true })
  void listen<string>('kova-db-links-changed', async ({ payload }) => {
    try {
      await listLinks()
      if (closed || adding.value || switching.value || loading.value) return
      if (payload === connectionId.value || (!connectionId.value && links.value.length)) {
        await switchTarget(connectionId.value)
      }
    } catch (cause) { toast(asDbError(cause).message) }
  }).then(stop => { if (closed) stop(); else stopLinks = stop }).catch(() => {})
  onBeforeUnmount(() => {
    stopLinks?.()
    closed = true
    if (explainRequest.value) projectExplain.value = null
    invalidate()
  })
  void loadQueryPreferences()

  return {
    links, connectionId, adding, editing, selectedLink, linked, profile, connection, database, locked,
    tables, collections, picked, collection, table, model, loading, awaitingConnection, history,
    saveDraft, loadHistory, error, switching, unlockedDialog, confirmation, unlockError, section, plan,
    planSql, planIndex, openIndex, planError, planLoading, connectTarget, prepare, loadedStore,
    component, active, childKey, switchTarget, unlock, lockWrites, openDatabase, useSql, shortcuts,
  }
}
