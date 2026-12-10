<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { acceptCompletion, CompletionContext } from '@codemirror/autocomplete'
import { save } from '@tauri-apps/plugin-dialog'
import { Compartment, EditorState } from '@codemirror/state'
import { drawSelection, EditorView, keymap, lineNumbers } from '@codemirror/view'
import { asDbError, dbQueryCancel, dbQueryExecute, dbQueryExplain, dbQueryFileSave, dbQueryPage, dbQueryPreview, dbQueryPreviewRelease, dbQueryRelease, dbQuerySplit, dbSchemaCompletion, dbTree,
  type CompletionTable, type DbKind, type PlanNode, type QueryPlan, type QueryPreview, type QueryResult, type QueryStatement } from '../api'
import { isBrowsable } from '../connections'
import { emptyBuffer } from '../editBuffer'
import { confirm, connById, connect, db, openStructure, tabCommands, toast, withWriteLock, type Tab } from '../store'
import { queryEditorExtensions, queryEditorHighlight, queryLanguage, snippetSource, statementAt } from '../queryEditor'
import DataGrid, { type CellPos } from './DataGrid.vue'
import ExportModal from './ExportModal.vue'
import LockChip from './LockChip.vue'
import { sqlFilter } from '../queryFiles'
import QueryPlanTree from './QueryPlanTree.vue'
import { shortcutKey } from '../databaseShortcuts'
import { indexCandidate } from '../queryIndex'
import { completionCache, loadQueryPreferences, queryPreferences } from '../queryState'

const props = defineProps<{ tab: Tab }>()
const emit = defineEmits<{ draft: [sql: string] }>()
const id = props.tab.id
const host = ref<HTMLElement>()
const editor = shallowRef<EditorView>()
const language = new Compartment()
const preferences = new Compartment()
const showResults = ref(true)
const text = ref(props.tab.queryText ?? '')
const databases = ref<string[]>([])
const database = computed(() => props.tab.queryDatabase ?? '')
const connection = computed(() => connById(props.tab.connId))
const kind = computed<DbKind>(() => connection.value?.kind ?? 'sqlite')
const targets = computed(() => db.connections.filter((c) => isBrowsable(c.kind) && (props.tab.embedded ? c.id === props.tab.connId : !c.id.startsWith('project-tab:'))))
const metadata = shallowRef<CompletionTable[]>([])
const metadataStatus = ref('')
const targetError = ref('')
const targetLoading = ref(false)
const ready = computed(() => Boolean(connection.value) && !targetLoading.value && !targetError.value)
const error = ref('')
const busy = ref(false)
const job = ref('')
const stop = ref(false)
const exportOpen = ref(false)
const activeCell = ref<CellPos | null>(null)
const selection = ref<number[]>([])
const buffer = emptyBuffer()

interface Result { key: string; sql: string; line: number; data?: QueryResult; plan?: QueryPlan; target?: { id: string; database: string }; kind?: DbKind; error?: string; page: number }
const results = ref<Result[]>([])
const resultIndex = ref(0)
const result = computed(() => results.value[resultIndex.value])
const paging = ref(false)
const analyze = ref(false)
const rowLabel = (count: number) => count === 1 ? '1 row' : `${count} rows`
let disposed = false
let sequence = 0
const instanceId = crypto.randomUUID()
const preview = ref<QueryPreview>()
const previewIndex = ref(false)
let previewChoice: ((value: boolean) => void) | undefined
const activePreview = computed(() => previewIndex.value ? preview.value : undefined)
watch(previewIndex, () => { activeCell.value = null; selection.value = [] })

function showPreview(value: QueryPreview): Promise<boolean> {
  preview.value = value
  previewIndex.value = true
  return new Promise((resolve) => { previewChoice = resolve })
}

function closePreview(confirmed: boolean): void {
  const choice = previewChoice
  preview.value = undefined
  previewIndex.value = false
  previewChoice = undefined
  choice?.(confirmed)
}

async function prepare(key: string, connId: string, name: string, sql: string): Promise<string | null | false> {
  showResults.value = true
  const value = await dbQueryPreview(key, connId, name, sql)
  if (!value) return null
  if (!stop.value && !disposed && await showPreview(value)) return value.approval
  await dbQueryPreviewRelease(value.approval)
  return false
}

// One promise per connection/database, shared across query tabs. A
// reconnected target gets fresh metadata via Refresh.
async function loadMetadata(): Promise<void> {
  const conn = connection.value
  if (!queryPreferences.value.metadataCompletion || !conn || !isBrowsable(conn.kind)) return
  const name = database.value
  if (targetLoading.value && !name) return
  const key = JSON.stringify([conn.id, name])
  let pending = completionCache.get(key)
  if (!pending) {
    pending = dbSchemaCompletion(conn.id, name)
    completionCache.set(key, pending)
  }
  metadataStatus.value = 'Loading schema…'
  try {
    const tables = await pending
    if (connection.value?.id === conn.id && database.value === name) {
      metadata.value = tables
      metadataStatus.value = ''
    }
  } catch (e) {
    completionCache.delete(key)
    if (connection.value?.id === conn.id && database.value === name) metadataStatus.value = `Schema unavailable. ${asDbError(e).message}`
  }
}

watch(() => props.tab.connId, async (value, previous) => {
  databases.value = []
  targetError.value = ''
  if (previous !== undefined && previous !== value) props.tab.queryDatabase = ''
  if (!value) { targetLoading.value = false; return }
  const conn = connById(value)
  if (!conn || !isBrowsable(conn.kind)) { targetLoading.value = false; return }
  targetLoading.value = true
  try {
    if (!(await connect(value))) throw db.live[value]?.error ?? new Error('Could not connect.')
    const options = props.tab.embedded ? [props.tab.queryDatabase || conn.database] : (await dbTree(value, [])).map((node) => node.name)
    if (props.tab.connId !== value) return
    databases.value = options
    if (!options.includes(database.value)) props.tab.queryDatabase = options.includes(conn.database) ? conn.database : options[0] ?? ''
  } catch (e) {
    if (props.tab.connId === value) targetError.value = asDbError(e).message
  } finally {
    if (props.tab.connId === value) {
      targetLoading.value = false
      if (editor.value?.hasFocus) void loadMetadata()
    }
  }
}, { immediate: true })

watch([() => props.tab.connId, database], () => {
  metadata.value = []
  metadataStatus.value = ''
  if (editor.value?.hasFocus) void loadMetadata()
})
watch([kind, metadata, () => queryPreferences.value.metadataCompletion], () => editor.value?.dispatch({
  effects: language.reconfigure(queryLanguage(kind.value, queryPreferences.value.metadataCompletion ? metadata.value : [])),
}))
function editorOptions() {
  const prefs = queryPreferences.value
  return [EditorState.tabSize.of(prefs.tabSize), EditorView.theme({ '&': { fontSize: prefs.fontSize + 'px' } }),
    queryEditorHighlight(prefs.theme === 'light')]
}
watch(() => queryPreferences.value, () => editor.value?.dispatch({ effects: preferences.reconfigure(editorOptions()) }))
watch(resultIndex, () => { activeCell.value = null; selection.value = [] })

function replaceText(value: string): void {
  const view = editor.value
  if (view) view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: value } })
}

async function saveFile(): Promise<void> {
  if (props.tab.queryPartial) return
  try {
    const file = props.tab.queryPath || await save({ title: 'Save SQL file', defaultPath: 'query.sql', filters: sqlFilter })
    if (!file) return
    const snapshot = text.value
    await dbQueryFileSave(file, snapshot)
    props.tab.queryPath = file
    props.tab.querySavedText = snapshot
    props.tab.title = file.split(/[\\/]/).pop() || props.tab.title
    db.pending[id] = Number(snapshot !== text.value)
    toast('Saved SQL file.')
  } catch (e) { error.value = asDbError(e).message }
}

async function formatSql(): Promise<void> {
  if (props.tab.queryPartial) return
  const dialect = kind.value === 'postgres' ? 'postgresql' : kind.value
  try {
    const { format } = await import('sql-formatter')
    replaceText(format(text.value, { language: dialect === 'redis' || dialect === 'mongodb' ? 'sql' : dialect }))
  }
  catch (e) { error.value = e instanceof Error ? e.message : 'Could not format the SQL.' }
}

async function statements(mode: 'cursor' | 'selection' | 'all'): Promise<QueryStatement[]> {
  const view = editor.value
  if (!view) return []
  const range = view.state.selection.main
  if (mode === 'selection' && range.empty) return []
  const source = mode === 'selection' ? view.state.sliceDoc(range.from, range.to) : text.value
  const all = await dbQuerySplit(source, kind.value)
  if (mode !== 'cursor') return all
  const match = statementAt(all, source, range.head)
  return match ? [match] : []
}

async function reviewProjectStatement(sql: string): Promise<boolean> {
  const first = sql.replace(/^\s*(?:(?:--[^\n]*|\/\*[\s\S]*?\*\/)\s*)*/, '')
  if (/^(?:SELECT|WITH)\b/i.test(first) && !/\b(?:INSERT|UPDATE|DELETE|INTO|MERGE|CALL)\b/i.test(first)) return true
  const object = /^(?:DROP\s+(?:TABLE|VIEW)(?:\s+IF\s+EXISTS)?|TRUNCATE(?:\s+TABLE)?)\s+((?:[\w$]+|`[^`]+`|"[^"]+")(?:\s*\.\s*(?:[\w$]+|`[^`]+`|"[^"]+"))*)/i.exec(first)?.[1]
  const destructive = /^(?:DROP|TRUNCATE)\b/i.test(first)
  const parts = object?.match(/`[^`]+`|"[^"]+"|[\w$]+/g)
  const confirmedName = parts?.[parts.length - 1]?.replace(/^[`"]|[`"]$/g, '')
  return confirm({ title: 'Run this write statement?', body: sql, action: 'Run statement',
    danger: destructive, typeText: destructive ? confirmedName ?? connection.value?.database : null })
}

async function run(mode: 'cursor' | 'selection' | 'all'): Promise<void> {
  const target = connection.value
  if (!target || !editor.value || busy.value || !ready.value) return
  const databaseName = database.value
  busy.value = true
  showResults.value = true
  error.value = ''
  stop.value = false
  try {
    const list = await statements(mode)
    if (!list.length) { error.value = 'There is no SQL statement to run.'; return }
    await dbQueryRelease(results.value.map((r) => r.key))
    results.value = []
    for (const statement of list) {
      if (stop.value || disposed) break
      const key = `${instanceId}:${++sequence}`
      const item: Result = { key, sql: statement.sql, line: statement.line + (props.tab.queryFirstLine ?? 1) - 1, kind: target.kind, page: 1 }
      job.value = key
      try {
        const approval = (props.tab.embedded || queryPreferences.value.confirmWrites) ? await prepare(key, target.id, databaseName, statement.sql) : null
        if (approval === false) break
        if (!approval && props.tab.embedded && !await reviewProjectStatement(statement.sql)) break
        try {
          if (stop.value || disposed) break
          const data = await withWriteLock(target.id, () => {
            if (stop.value) return Promise.reject(new Error('Query canceled.'))
            return dbQueryExecute(key, target.id, databaseName, statement.sql, approval)
          })
          if (!data) break
          item.data = data
        } finally { if (approval) await dbQueryPreviewRelease(approval) }
      } catch (e) {
        const failure = asDbError(e)
        item.error = failure.detail || failure.message
      } finally { job.value = '' }
      if (disposed) { await dbQueryRelease([key]); break }
      results.value.push(item)
      resultIndex.value = results.value.length - 1
    }
  } catch (e) { error.value = asDbError(e).message }
  finally { busy.value = false }
}

async function explain(): Promise<void> {
  const conn = connection.value
  if (!conn || busy.value || !ready.value) return
  const name = database.value
  showResults.value = true
  busy.value = true
  stop.value = false
  error.value = ''
  try {
    const [statement] = await statements('cursor')
    if (!statement) { error.value = 'Put the cursor in a statement to explain.'; return }
    if (analyze.value && !conn.production && !/^\s*SELECT\b/i.test(statement.sql)) {
      if (!(await confirm({ title: 'Run with analysis?', body: 'Analysis runs the statement. Kova rolls back changes in a transaction.', action: 'Run analysis' }))) return
    }
    if (stop.value || disposed) return
    const key = `${instanceId}:${++sequence}`
    const item: Result = { key, sql: statement.sql, kind: conn.kind, line: statement.line, page: 1, target: { id: conn.id, database: name } }
    job.value = key
    try { item.plan = await dbQueryExplain(key, conn.id, name, statement.sql, analyze.value) }
    catch (e) { const err = asDbError(e); item.error = err.detail || err.message }
    results.value.push(item)
    resultIndex.value = results.value.length - 1
  } catch (e) { error.value = asDbError(e).message }
  finally { job.value = ''; busy.value = false }
}

function suggestion(node: PlanNode) {
  const item = result.value
  return item?.target && indexCandidate(node, item.sql)
}

function suggestIndex(node: PlanNode): void {
  const item = result.value
  const candidate = suggestion(node)
  if (!item?.target || !candidate) return
  const mysql = item.kind === 'mysql' || item.kind === 'mariadb'
  if (props.tab.embedded) return
  openStructure(item.target.id, {
    database: mysql && candidate.schema ? candidate.schema : item.target.database,
    schema: item.kind === 'postgres' ? candidate.schema ?? 'public' : null,
    kind: 'table', name: candidate.table,
  }, { name: candidate.name, column: candidate.column })
}

async function manualPreview(): Promise<void> {
  const conn = connection.value
  if (!conn || busy.value || !ready.value) return
  const name = database.value
  showResults.value = true
  busy.value = true
  stop.value = false
  error.value = ''
  const key = `${instanceId}:${++sequence}`
  try {
    const [statement] = await statements('cursor')
    if (!statement) { error.value = 'Put the cursor in an UPDATE or DELETE statement.'; return }
    job.value = key
    const approval = await prepare(key, conn.id, name, statement.sql)
    if (approval === null) { error.value = 'Put the cursor in an UPDATE or DELETE statement.'; return }
    if (approval === false) return
    try {
      if (stop.value || disposed) return
      const data = await withWriteLock(conn.id, () => {
        if (stop.value) return Promise.reject(new Error('Query canceled.'))
        return dbQueryExecute(key, conn.id, name, statement.sql, approval)
      })
      if (data) {
        results.value.push({ key, sql: statement.sql, line: statement.line, data, page: 1, kind: conn.kind })
        resultIndex.value = results.value.length - 1
      }
    } finally { await dbQueryPreviewRelease(approval) }
  } catch (e) { error.value = asDbError(e).message }
  finally { busy.value = false; job.value = '' }
}

async function cancel(): Promise<void> {
  stop.value = true
  if (preview.value) closePreview(false)
  if (job.value) {
    try { await dbQueryCancel(job.value) }
    catch (e) { error.value = asDbError(e).message }
  }
}

async function loadMore(): Promise<void> {
  const item = result.value
  if (!item?.data || paging.value) return
  paging.value = true
  try {
    item.data.rows.push(...await dbQueryPage(item.key, item.page++))
    item.data.more = item.data.rows.length < item.data.count
  } catch (e) {
    item.page--
    error.value = asDbError(e).message
  } finally { paging.value = false }
}

const hasSelection = ref(false)
function expandSnippet(view: EditorView): boolean {
  const range = view.state.selection.main
  if (view.state.readOnly || !range.empty) return false
  const context = new CompletionContext(view.state, range.head, false)
  const completion = snippetSource(context)
  const text = completion && view.state.sliceDoc(completion.from, range.head)
  const snippet = queryPreferences.value.snippets.find((s) => s.enabled && s.prefix === text)
  if (!completion || !snippet) return acceptCompletion(view)
  view.dispatch({ changes: { from: completion.from, to: range.head, insert: snippet.body },
    selection: { anchor: completion.from + snippet.body.length } })
  return true
}

onMounted(() => {
  if (!host.value) return
  editor.value = new EditorView({
    parent: host.value,
    state: EditorState.create({ doc: text.value, extensions: [
      queryEditorExtensions, lineNumbers({ formatNumber: (n) => String(n + (props.tab.queryFirstLine ?? 1) - 1) }),
      drawSelection(), EditorState.readOnly.of(!!props.tab.queryPartial),
      language.of(queryLanguage(kind.value, metadata.value)), preferences.of(editorOptions()),
      keymap.of([
        { key: 'Tab', run: expandSnippet },
      ]),
      EditorView.updateListener.of((update) => {
        hasSelection.value = !update.state.selection.main.empty
        if (update.docChanged) {
          text.value = update.state.doc.toString()
          props.tab.queryText = text.value
          if (props.tab.embedded) emit('draft', text.value)
          db.pending[id] = Number(text.value !== props.tab.querySavedText)
        }
      }),
    ] }),
  })
  const view = editor.value
  if (props.tab.queryLine) {
    const n = Math.min(view.state.doc.lines, Math.max(1, props.tab.queryLine - (props.tab.queryFirstLine ?? 1) + 1))
    const line = view.state.doc.line(n)
    view.dispatch({ selection: { anchor: line.from, head: line.to }, effects: EditorView.scrollIntoView(line.from, { y: 'center' }) })
    hasSelection.value = line.from !== line.to
  }
  void nextTick(() => view.focus())
  void loadQueryPreferences().catch((e) => { error.value = asDbError(e).message })
  tabCommands.set(id, {
    save: () => { void saveFile() },
    runQuery: () => { void run('cursor') },
    runSelection: () => { void run('selection') },
    runAll: () => { void run('all') },
    formatQuery: () => { void formatSql() },
    explainQuery: () => { void explain() },
    previewQuery: () => { void manualPreview() },
    toggleResults: () => { showResults.value = !showResults.value },
    dispose,
    running: () => busy.value, exportData: () => { if (result.value?.data?.columns.length) exportOpen.value = true },
    refresh: () => {
      completionCache.delete(JSON.stringify([props.tab.connId, database.value]))
      void loadMetadata()
    },
  })
})

function dispose(): void {
  if (disposed) return
  disposed = true
  void cancel()
  const keys = results.value.map((r) => r.key)
  results.value = []
  void dbQueryRelease(keys).catch(() => {})
}

onBeforeUnmount(() => {
  dispose()
  editor.value?.destroy()
  if (!db.tabs.some((tab) => tab.id === id)) tabCommands.delete(id)
})
</script>

<template>
  <section class="dq">
    <div class="dq-toolbar" role="toolbar" aria-label="Query">
      <button type="button" class="kd-btn pri sm" :disabled="busy || !ready" @click="run('cursor')">Run <kbd>{{ shortcutKey('run', queryPreferences.shortcuts).split('+').join(' ') }}</kbd></button>
      <button type="button" class="kd-btn sm" :disabled="busy || !ready || !hasSelection" @click="run('selection')">Run selection</button>
      <button type="button" class="kd-btn sm" :disabled="busy || !ready" @click="run('all')">Run all</button>
      <button v-if="busy" type="button" class="kd-btn sm" :disabled="stop" @click="cancel">Cancel query</button>
      <button type="button" class="kd-btn sm" :disabled="!text || tab.queryPartial" @click="formatSql">Format</button>
      <button type="button" class="kd-btn sm" :disabled="busy || !ready || !text" @click="explain">Explain</button>
      <button type="button" class="kd-btn sm" :disabled="busy || !ready || !text" @click="manualPreview">Preview changes</button>
      <label v-if="connection && kind !== 'sqlite' && !tab.embedded" class="dq-check"><input v-model="analyze" type="checkbox" :disabled="busy"> Analyze</label>
      <span class="kd-sp"></span>
      <div class="dq-target">
        <select v-model="tab.connId" class="kd-input" aria-label="Connection" :title="connection?.name" :disabled="busy || tab.embedded">
          <option :value="null">Choose a connection</option>
          <option v-for="c in targets" :key="c.id" :value="c.id">{{ c.name }}</option>
        </select>
        <select v-model="tab.queryDatabase" class="kd-input" aria-label="Database" :title="database" :disabled="busy || !databases.length || tab.embedded">
          <option v-if="!databases.length" value="">Default database</option>
          <option v-for="name in databases" :key="name">{{ name }}</option>
        </select>
        <LockChip v-if="connection?.production" :conn-id="connection.id" compact />
      </div>
    </div>
    <div v-if="targetError || error" class="dq-notice" role="alert">{{ targetError || error }}</div>
    <div v-if="tab.queryPartial" class="dq-summary">Read-only excerpt of a large SQL file. Use Run SQL file to execute the full file.</div>
    <div ref="host" class="dq-editor" @focusin="loadMetadata"></div>
    <div v-show="showResults" class="dq-results">
      <div class="dq-result-tabs" role="tablist" aria-label="Query results">
        <button v-for="(item, index) in results" :key="item.key" type="button" role="tab" class="kd-btn quiet sm"
          :aria-selected="index === resultIndex && !previewIndex" @click="resultIndex = index; previewIndex = false">{{ item.plan ? 'Explain' : item.error || !item.data?.columns.length ? 'Message' : 'Result' }} {{ index + 1 }}</button>
        <button v-if="preview" type="button" class="kd-btn quiet sm" role="tab" :aria-selected="previewIndex" @click="previewIndex = true">Preview changes</button>
        <span class="kd-sp"></span>
        <span v-if="busy && !preview" role="status">Running…</span>
        <span v-else-if="targetLoading" role="status">Connecting…</span>
        <span v-else-if="metadataStatus" role="status">{{ metadataStatus }}</span>
        <button v-if="!previewIndex && result?.data?.columns.length" class="kd-btn sm" type="button" @click="exportOpen = true">Export…</button>
      </div>
      <div v-if="activePreview" class="dq-result-body dq-preview" role="tabpanel" aria-label="Write preview">
        <div class="dq-summary">{{ activePreview.reason || 'Read-only preview. Review the affected rows before running the write.' }}</div>
        <pre v-if="activePreview.sql">{{ activePreview.sql }}</pre>
        <DataGrid v-if="activePreview.data" v-model:active="activeCell" v-model:selected="selection"
          :columns="activePreview.data.columns" :rows="activePreview.data.rows" :buffer="buffer" :sorts="[]" :hidden="[]" :offset="0"
          :preview="{ deleted: activePreview.deleted, updated: activePreview.updated }" read-only />
        <div class="dq-summary">
          <div v-if="activePreview.data">
            <strong>{{ rowLabel(activePreview.data.count) }} matched in {{ activePreview.table }}</strong>
            <div>Runs in a transaction. A different row count rolls back the write.</div>
            <div v-if="activePreview.data.count > activePreview.data.rows.length">Showing the first {{ activePreview.data.rows.length }} rows.</div>
          </div>
          <span class="kd-sp"></span>
          <button type="button" class="kd-btn quiet sm" @click="closePreview(false)">Cancel</button>
          <button type="button" class="kd-btn pri sm" @click="closePreview(true)">{{ activePreview.data ? `Run ${activePreview.deleted ? 'DELETE' : 'UPDATE'} on ${rowLabel(activePreview.data.count)}` : 'Run without preview' }}</button>
        </div>
      </div>
      <div v-else-if="result?.data" class="dq-result-body" role="tabpanel" :aria-label="`Result ${resultIndex + 1}`">
        <DataGrid v-if="result.data.columns.length" :key="result.key" v-model:active="activeCell" v-model:selected="selection"
          :columns="result.data.columns" :rows="result.data.rows" :buffer="buffer" :sorts="[]" :hidden="[]" :offset="0" read-only />
        <div class="dq-summary" role="status">
          <span>{{ result.data.columns.length ? `${result.data.rows.length} of ${rowLabel(result.data.count)}` : `${rowLabel(result.data.affected)} affected` }} · {{ result.data.ms }} ms</span>
          <button v-if="result.data.more" type="button" class="kd-btn sm" :disabled="paging" @click="loadMore">Load more</button>
        </div>
      </div>
      <div v-else-if="result?.plan" class="dq-plan" role="tabpanel" aria-label="Execution plan">
        <div class="dq-summary">{{ result.plan.analyzed ? 'Execution plan with analysis' : 'Estimated execution plan' }} · {{ result.plan.ms }} ms</div>
        <QueryPlanTree :nodes="result.plan.nodes" :can-suggest="(node) => !tab.embedded && !!suggestion(node)"
          @suggest="suggestIndex" />
        <details><summary>Raw output</summary><pre>{{ result.plan.raw }}</pre></details>
      </div>
      <div v-else-if="result?.error" class="dq-notice" role="alert">Line {{ result.line }}. {{ result.error }}</div>
      <div v-else class="dq-summary">{{ busy ? 'Waiting for results…' : 'Run a statement to see its results.' }}</div>
    </div>
    <ExportModal v-if="exportOpen && result?.data && connection" :result-key="result.key" :conn-id="connection.id" :kind="result.kind ?? kind"
      :table="{ name: 'query_result', database, schema: null, kind: 'table' }" :columns="result.data.columns"
      :rows="result.data.rows" :total="result.data.count" @close="exportOpen = false" />
  </section>
</template>
