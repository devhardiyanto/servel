<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { EditorState } from '@codemirror/state'
import { drawSelection, EditorView, keymap, lineNumbers } from '@codemirror/view'
import { asDbError, dbQueryCancel, dbQueryExecute, dbQueryExplain, dbQueryPage, dbQueryPreview, dbQueryPreviewRelease, dbQueryRelease,
  type DbKind, type PlanNode, type QueryPlan, type QueryPreview, type QueryResult } from '../api'
import { emptyBuffer } from '../editBuffer'
import { confirm, db, openFoundRows, openStructure, tabCommands, withWriteLock, type Tab } from '../store'
import { gridSource } from '../gridSource'
import { queryEditorExtensions, queryLanguage } from '../queryEditor'
import DataGrid, { type CellPos } from './DataGrid.vue'
import ExportModal from './ExportModal.vue'
import { pageRowIndices } from '../exportText'
import LockChip from './LockChip.vue'
import QueryPlanTree from './QueryPlanTree.vue'
import { shortcutKey } from '../databaseShortcuts'
import { indexCandidate } from '../queryIndex'
import { completionCache, loadQueryPreferences, queryPreferences } from '../queryState'
import { useQueryDocument } from './useQueryDocument'

const props = defineProps<{ tab: Tab }>()
const emit = defineEmits<{ draft: [sql: string] }>()
const id = props.tab.id
const host = ref<HTMLElement>()
const {
  editor, language, preferences, text, databases, database, connection, kind, targets, metadata,
  metadataStatus, targetError, targetLoading, ready, error, loadMetadata, editorOptions, saveFile,
  formatSql, statements, hasSelection, expandSnippet,
} = useQueryDocument(props, id)
const showResults = ref(true)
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
const rowLabel = (count: number) => count === 1 ? '1 row' : `${count.toLocaleString('en-US')} rows`
const gridTarget = computed(() => {
  const item = result.value
  return item?.data?.columns.length && item.target && !props.tab.embedded ? gridSource(item.sql, item.kind ?? kind.value, item.target.database) : null
})
function openInGrid(): void {
  const g = gridTarget.value
  const conn = result.value?.target?.id
  if (g && conn) openFoundRows(conn, g.table, '', g.filters, g.sorts)
}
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

watch(resultIndex, () => { activeCell.value = null; selection.value = [] })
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
      const item: Result = { key, sql: statement.sql, line: statement.line + (props.tab.queryFirstLine ?? 1) - 1, kind: target.kind, page: 1, target: { id: target.id, database: databaseName } }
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
  finally {
    busy.value = false
    if (db.queryCursor[id]) db.queryCursor[id].ran = results.value.length
  }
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
        if (update.selectionSet || update.docChanged || !db.queryCursor[id]) {
          const head = update.state.selection.main.head
          const line = update.state.doc.lineAt(head)
          db.queryCursor[id] = { line: line.number + (props.tab.queryFirstLine ?? 1) - 1, col: head - line.from + 1, ran: db.queryCursor[id]?.ran ?? 0 }
        }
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
  db.queryCursor[id] = { line: props.tab.queryFirstLine ?? 1, col: 1, ran: 0 }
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
      <button v-if="busy" type="button" class="kd-btn sm" :disabled="stop" @click="cancel">Cancel query</button>
      <button type="button" class="kd-btn sm" :disabled="!text || tab.queryPartial" @click="formatSql">Format</button>
      <button type="button" class="kd-btn sm" :disabled="busy || !ready || !text" @click="explain">Explain</button>
      <button type="button" class="kd-btn sm" :disabled="busy || !ready || !text" @click="manualPreview">Preview changes</button>
      <label v-if="connection && kind !== 'sqlite' && kind !== 'mssql' && !tab.embedded" class="dq-check"><input v-model="analyze" type="checkbox" :disabled="busy"> Analyze</label>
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
          :aria-selected="index === resultIndex && !previewIndex" @click="resultIndex = index; previewIndex = false">{{ item.plan ? 'Explain' : item.error || !item.data?.columns.length ? 'Message' : 'Result' }} {{ index + 1 }}<template v-if="item.data?.columns.length"> · {{ rowLabel(item.data.count) }}</template></button>
        <button v-if="preview" type="button" class="kd-btn quiet sm" role="tab" :aria-selected="previewIndex" @click="previewIndex = true">Preview changes</button>
        <span class="kd-sp"></span>
        <span v-if="busy && !preview" role="status">Running…</span>
        <span v-else-if="targetLoading" role="status">Connecting…</span>
        <span v-else-if="metadataStatus" role="status">{{ metadataStatus }}</span>
        <span v-else-if="!previewIndex && result?.data" role="status">{{ result.data.columns.length ? (result.data.more ? `${result.data.rows.length} of ${rowLabel(result.data.count)}` : rowLabel(result.data.count)) : `${rowLabel(result.data.affected)} affected` }} · {{ result.data.ms }} ms</span>
        <button v-if="!previewIndex && result?.data?.columns.length" class="kd-btn sm" type="button" @click="exportOpen = true">Export…</button>
        <button v-if="!previewIndex && result?.data?.columns.length && !tab.embedded" class="kd-btn sm" type="button" :disabled="!gridTarget"
          :title="gridTarget ? `Open ${gridTarget.table.name} as an editable table with this filter` : 'Works for a SELECT from one table, filtered with AND'" @click="openInGrid">Open in grid</button>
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
        <div v-if="result.data.more" class="dq-summary">
          <span>Showing {{ result.data.rows.length.toLocaleString('en-US') }} of {{ rowLabel(result.data.count) }}</span>
          <button type="button" class="kd-btn sm" :disabled="paging" @click="loadMore">Load more</button>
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
      :rows="result.data.rows" :total="result.data.count" :selected="pageRowIndices(selection, 0)" @close="exportOpen = false" />
  </section>
</template>
