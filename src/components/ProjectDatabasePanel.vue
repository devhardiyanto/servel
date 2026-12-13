<script setup lang="ts">
import '@/database/db.css'
import '@/database/nosql.css'
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { registerDatabaseGuard } from '@/composables/useUnsavedGuard'
import { openEditor } from '@/editor/api'
import type { Project } from '@/types/mise'
import {
  dbConnections, type Connection, asDbError, dbDatabaseTables, dbLock, dbProjectDatabaseClose, dbProjectDatabaseExplain, dbProjectDatabaseModel,
  dbProjectDatabasePrepare, dbProjectDatabaseUnlock, dbProjectDatabaseWindow, dbProjectQueryDraft, dbQueryHistory, dbTree,
  type PlanNode, type ProjectDatabase, type QueryHistoryEntry, type QueryPlan, type TableRef, type TreeNode,
} from '@/database/api'
import { address, kindLabel } from '@/database/connections'
import { errorMessage, tableId, tableName } from '@/database/databaseTools'
import { closeDialog, confirm, connect, db, refreshLock, tabCommands, toast, writesLocked, type Tab } from '@/database/store'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import SshPrompt from '@/database/components/SshPrompt.vue'
import EnvLinkDialog from '@/database/components/EnvLinkDialog.vue'
import TableTab from '@/database/components/TableTab.vue'
import QueryTab from '@/database/components/QueryTab.vue'
import StructureTab from '@/database/components/StructureTab.vue'
import RedisTab from '@/database/components/RedisTab.vue'
import MongoTab from '@/database/components/MongoTab.vue'
import QueryPlanTree from '@/database/components/QueryPlanTree.vue'
import ConfirmDialog from '@/database/components/ConfirmDialog.vue'
import Modal from '@/database/components/Modal.vue'
import { chord } from '@/editor/keys'
import { shortcutKey } from '@/database/databaseShortcuts'
import { loadQueryPreferences, queryPreferences } from '@/database/queryState'
import { indexCandidate } from '@/database/queryIndex'
import { projectExplain } from '@/database/projectExplain'

const props = defineProps<{ project: Project }>()
const emit = defineEmits<{ environment: []; inspector: [] }>()
const links = shallowRef<Connection[]>([])
const connectionId = ref('')
const adding = ref(false)
let stopLinks: UnlistenFn | undefined
async function listLinks() {
  const projectId = props.project.id
  const all = await dbConnections()
  if (projectId === props.project.id && !closed) links.value = all.filter(c => c.link?.projectId === projectId)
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
</script>

<template>
  <section class="kova-db project-db" aria-label="Project database" @keydown="shortcuts">
    <EnvLinkDialog v-if="adding" :existing="editing" :project-id="project.id" @saved="linked" @close="adding = false; editing = undefined" />
    <SshPrompt />
    <header class="dq-toolbar">
      <label v-if="links.length">Connection
        <select class="kd-input" :title="connection?.name" :value="connectionId" :disabled="switching || loading"
          @change="(event) => { const select = event.target as HTMLSelectElement; const id = select.value; select.value = connectionId; void switchTarget(id) }">
          <option v-for="entry in links" :key="entry.id" :value="entry.id">{{ entry.name }}</option>
        </select>
      </label>
      <button v-if="selectedLink" type="button" class="kd-btn sm" :disabled="switching || loading"
        @click="editing = selectedLink; adding = true">Edit connection…</button>
      <button type="button" class="kd-btn sm" :disabled="switching || loading" @click="adding = true">Add connection from env…</button>
      <span v-if="connection" class="kd-help" :title="address(connection)">{{ kindLabel(connection.kind) }} · {{ address(connection) }}</span>
      <span v-if="profile?.remote" class="kd-tag warn">Remote</span>
      <span v-if="profile?.guarded" class="kd-tag" :class="{ err: locked }">{{ locked ? 'Read-only' : 'Writes allowed for this tab' }}</span>
      <button v-if="profile?.guarded && locked && !awaitingConnection && !loading && !error" type="button" class="kd-btn sm" @click="confirmation = ''; unlockError = ''; unlockedDialog = true">Allow writes</button>
      <button v-else-if="profile?.guarded && !locked" type="button" class="kd-btn sm" @click="lockWrites">Lock writes</button>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn sm" @click="emit('environment')">Open Environment tab</button>
      <button type="button" class="kd-btn sm pri" :disabled="!connection" @click="openDatabase">Open in Kova Database</button>
    </header>
    <details v-if="profile?.sources.length" class="project-db-sources" :open="awaitingConnection || undefined">
      <summary>Where this connection comes from</summary>
      <table class="bd-grid"><thead><tr><th>Variable</th><th>Value</th><th>Source</th></tr></thead>
        <tbody><tr v-for="source in profile.sources" :key="source.key"><td>{{ source.key }}</td><td>{{ source.value ?? 'Configured' }}</td><td>{{ source.source }}</td></tr></tbody>
      </table>
    </details>
    <div v-if="awaitingConnection && connection" class="dq-toolbar">
      <button type="button" class="kd-btn sm pri" @click="connectTarget">Connect to {{ profile?.environment }}</button>
      <span v-if="profile?.remote" class="kd-help">This host is outside Kova.</span>
    </div>
    <p v-else-if="loading" class="dq-summary" role="status">Loading connection…</p>
    <div v-else-if="error" class="dq-notice" role="alert">
      <p>{{ error }}</p><button type="button" class="kd-btn sm" @click="connection ? connectTarget() : prepare()">Try again</button>
    </div>
    <p v-else-if="!connection" class="dq-summary">No database linked to this project</p>
    <template v-else>
      <div v-if="loadedStore === 'sql'" class="dq-toolbar">
        <button v-for="view in ['data', 'query', 'structure'] as const" :key="view" type="button" class="kd-btn sm"
          :aria-pressed="section === view" :disabled="view === 'structure' && !table" @click="section = view">{{ { data: 'Data', query: 'Query', structure: 'Structure' }[view] }}</button>
        <button v-if="plan || planError || planLoading" type="button" class="kd-btn sm" :aria-pressed="section === 'plan'" @click="section = 'plan'">Explain</button>
        <label v-if="tables.length && section !== 'query'">Table
          <select v-model="picked" class="kd-input" aria-label="Table">
            <optgroup label="Tables"><option v-for="item in tables.filter((entry) => entry.kind === 'table')" :key="tableId(item)" :value="tableId(item)">{{ tableName(item) }}</option></optgroup>
            <optgroup v-if="tables.some((entry) => entry.kind === 'view')" label="Views"><option v-for="item in tables.filter((entry) => entry.kind === 'view')" :key="tableId(item)" :value="tableId(item)">{{ tableName(item) }}</option></optgroup>
          </select>
        </label>
        <button v-if="section === 'query'" type="button" class="kd-btn sm" @click="loadHistory">History</button>
        <button v-if="model" type="button" class="kd-btn sm" @click="openEditor(project.path, model).catch((cause) => { unlockError = String(cause) })">Open model</button>
      </div>
      <label v-if="loadedStore === 'mongodb' && collections.length" class="dq-toolbar">Collection
        <select v-model="collection" class="kd-input" aria-label="Collection">
          <option v-for="item in collections" :key="item.name" :value="item.name">{{ item.name }} {{ item.detail ?? '' }}</option>
        </select>
      </label>
      <div v-if="loadedStore === 'sql' && section === 'plan'" class="project-db-plan">
        <p v-if="planLoading" role="status">Loading the estimated plan…</p>
        <p v-else-if="planError" class="dq-notice" role="alert">{{ planError }}</p>
        <template v-else-if="plan">
          <div class="kd-row"><p>Estimated execution plan · {{ plan.ms }} ms</p>
            <button type="button" class="kd-btn sm quiet" @click="emit('inspector')">Back to Inspector</button>
          </div>
          <pre>{{ planSql }}</pre>
          <QueryPlanTree :nodes="plan.nodes"  :can-suggest="(node) => !!planIndex(node)" @suggest="openIndex" />
          <details><summary>Raw output</summary><pre>{{ plan.raw }}</pre></details>
        </template>
      </div>
      <div v-else class="project-db-child">
        <KeepAlive :key="connection.id" :max="8">
          <component v-if="component && active" :is="component" :key="childKey" :tab="active"
            @structure="section = 'structure'" @data="section = 'data'" @query="useSql" @draft="saveDraft" />
        </KeepAlive>
        <p v-if="!component" class="dq-summary">{{ loadedStore === 'mongodb' ? 'This database has no visible collections.' : 'This database has no tables.' }}</p>
      </div>
    </template>
    <p v-if="unlockError && !unlockedDialog" class="dq-notice" role="alert">{{ unlockError }}</p>
    <p v-if="db.toast" class="dq-summary" role="status">{{ db.toast.text }}</p>
    <Modal v-if="history" title="Project query history" @close="history = null">
      <div class="kd-dbody">
        <p v-if="!history.length">No queries for this connection.</p>
        <div v-for="(entry, index) in history.slice(0, 100)" :key="index" class="dq-toolbar">
          <code>{{ entry.sql }}</code><button type="button" class="kd-btn sm" @click="useSql(entry.sql); history = null">Open query</button>
        </div>
      </div>
    </Modal>
    <Modal v-if="unlockedDialog" title="Allow writes in this tab" @close="unlockedDialog = false">
      <form class="kd-dbody" @submit.prevent="unlock">
        <label class="kd-f">Type {{ profile?.environment }} to continue
          <input v-model="confirmation" class="kd-input" data-autofocus autocomplete="off" />
        </label>
        <p class="kd-help">Permission ends when this tab closes or you switch connections.</p>
        <p v-if="unlockError" role="alert">{{ unlockError }}</p>
        <button type="submit" class="kd-btn sm danger" :disabled="confirmation !== profile?.environment">Allow writes</button>
      </form>
    </Modal>
    <ConfirmDialog v-if="db.dialog?.kind === 'confirm'" :title="db.dialog.title" :body="db.dialog.body" :action="db.dialog.action"
      :danger="db.dialog.danger" :type-text="db.dialog.typeText" @done="(ok) => { const dialog = db.dialog; db.dialog = null; if (dialog?.kind === 'confirm') dialog.resolve(ok) }" />
  </section>
</template>

<style scoped>
.project-db { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
.project-db-child { display: flex; flex-direction: column; min-height: 370px; height: min(58vh, 680px); }
.project-db-sources, .project-db-plan { padding: 8px 10px; min-width: 0; overflow: auto; }
.project-db-plan pre { white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
