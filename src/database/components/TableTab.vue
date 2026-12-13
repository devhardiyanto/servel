<script setup lang="ts">
// Tab data tabel (KD-D1–D4, X1, X2): WHERE dan ORDER BY, grid berhalaman,
// edit yang ditampung lalu disimpan lewat preview SQL dalam satu transaksi,
// panel sel, export. Production terkunci menonaktifkan aksi tulis.
import { computed, nextTick, onActivated, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import ContextMenu, { type MenuItem } from '@/editor/ContextMenu.vue'
import TableSearch from './TableSearch.vue'
import { searchType } from '../tableSearch'
import DataGrid, { type CellPos, type RowRef } from './DataGrid.vue'
import CellViewer from './CellViewer.vue'
import ChangesPreview from './ChangesPreview.vue'
import ExportModal from './ExportModal.vue'
import ErrorState from './ErrorState.vue'
import Icon from './Icon.vue'
import Modal from './Modal.vue'
import { asDbError, dbQueryCancel, dbStructure, dbRows, type ApplyResult, type CellValue, type DbError, type RowsPage, type RowsQuery, type Sort, type TableRef, type Filter } from '../api'
import { editText } from '../cells'
import {
  addInsert, emptyBuffer, isDeleted, keyId, markDeleted, removeInsert, rowKey, setCell, setInsertCell, summarize, summaryText, toChanges, toggleDelete, changesLabel,
} from '../editBuffer'
import { formatOrderBy, formatWhere, parseOrderBy, parseWhere, quoteValue, toggleSort, withFilter } from '../filterText'
import { confirm, connById, copyText, db, openDatabaseTool, openQueryTab, openStructure, requestUnlock, tabCommands, toast, writesLocked, type Tab } from '../store'
import { MAX_RETRIES, retryDelay } from '../timing'

const props = defineProps<{ tab: Tab }>()
const emit = defineEmits<{ structure: []; query: [sql: string] }>()
const connId = props.tab.connId!
const table = props.tab.table as TableRef
const conn = computed(() => connById(connId))

const limit = ref(200)
const offset = ref(0)
const sorts = ref<Sort[]>([])
const filters = ref<Filter[]>(props.tab.foundFilters ?? [])
const chosenFilter = ref<{ column: string; op: Filter['op']; value: string } | null>(null)
function applyFilter(): void {
  if (chosenFilter.value) setFilters(withFilter(filters.value, { ...chosenFilter.value, value: chosenFilter.value.op === 'null' || chosenFilter.value.op === 'notNull' ? null : chosenFilter.value.value }))
  chosenFilter.value = null
}
function showQuery(sql: string): void {
  if (props.tab.embedded) emit('query', sql)
  else openQueryTab(sql, connId, table.database)
}
const whereText = ref(formatWhere(filters.value))
const orderText = ref('')
const whereError = ref('')
const orderError = ref('')

const page = ref<RowsPage | null>(null)
const loading = ref(false)
const error = ref<DbError | null>(null)
const buffer = reactive(emptyBuffer())
const selected = ref<number[]>([])
const active = ref<CellPos | null>(null)
const hidden = ref<string[]>([])
const viewer = ref<{ ref: RowRef; column: string } | null>(null)
const preview = ref<'save' | 'sql' | null>(null)
const exporting = ref(false)
const menu = ref<{ x: number; y: number; items: MenuItem[]; label: string } | null>(null)
const lost = ref<{ attempt: number; at: number } | null>(null)
const gave = ref(false)
const grid = ref<InstanceType<typeof DataGrid> | null>(null)

const locked = computed(() => writesLocked(connId))
const readOnlyReason = computed(() => page.value?.readOnlyReason ?? null)
const readOnly = computed(() => !!readOnlyReason.value || locked.value || table.kind === 'view')
const summary = computed(() => summarize(buffer))
const columns = computed(() => page.value?.columns ?? [])
const rows = computed(() => page.value?.rows ?? [])
type Search = NonNullable<RowsQuery['search']>
const search = ref<Search>()
const searchBar = ref<InstanceType<typeof TableSearch> | null>(null)
const searchError = ref('')
const runningKey = ref('')
let largestCount = 0
const query = computed<RowsQuery>(() => ({ offset: offset.value, limit: limit.value, sort: sorts.value, filters: filters.value, search: search.value }))
const total = computed(() => page.value?.total ?? null)
const hasNext = computed(() => (total.value !== null ? offset.value + limit.value < total.value : rows.value.length === limit.value))
const reconnectIn = computed(() => (lost.value ? Math.max(0, Math.ceil((lost.value.at - db.now) / 1000)) : 0))

let retryTimer: ReturnType<typeof setTimeout> | null = null
let seq = 0

function stopSearch() {
  if (!runningKey.value) return
  seq++
  void dbQueryCancel(runningKey.value).catch(cause => toast(asDbError(cause).message))
  runningKey.value = ''
  loading.value = false
}

async function applySearch(next?: Search) {
  if (next && largestCount >= 100000) {
    const schema = await dbStructure(connId, table).catch(() => null)
    const included = columns.value.filter(c => searchType(c.type) === 'text' && (!next.columns.length || next.columns.includes(c.name)))
    if (included.some(c => !c.primaryKey && !schema?.indexes.some(idx => idx.columns[0] === c.name))) {
      const ok = await confirm({
        title: 'Search a large table?',
        body: 'Some text columns may have no index. Scanning this table can be slow. You can stop the search while it runs.',
        action: 'Search',
      })
      if (!ok) return
    }
  }
  await fetchPage({ ...query.value, offset: 0, search: next })
}

async function load(): Promise<void> {
  await fetchPage(query.value)
}

async function fetchPage(request: RowsQuery): Promise<void> {
  stopSearch()
  const s = ++seq
  loading.value = true
  searchError.value = ''
  if (request.search) runningKey.value = 'rows:' + crypto.randomUUID()
  try {
    const p = await dbRows(connId, table, request.search
      ? { ...request, search: { ...request.search, key: runningKey.value } } : request)
    if (s !== seq) return
    largestCount = Math.max(largestCount, p.total ?? Number.POSITIVE_INFINITY)
    search.value = request.search
    offset.value = request.offset
    page.value = p
    error.value = null
    lost.value = null
    gave.value = false
    if (active.value && active.value.row >= p.rows.length + buffer.inserts.length) active.value = null
    selected.value = selected.value.filter((i) => i < p.rows.length + buffer.inserts.length)
  } catch (e) {
    if (s !== seq) return
    const err = asDbError(e)
    if (err.message.startsWith('Search at character ')) {
      searchError.value = err.message
      return
    }
    // Koneksi putus saat data sudah tampil: coba lagi otomatis, edit tetap.
    if (page.value && (err.kind === 'network' || err.kind === 'timeout')) scheduleRetry(err)
    else error.value = err
  } finally {
    if (s === seq) { loading.value = false; runningKey.value = '' }
  }
}

function scheduleRetry(err: DbError): void {
  const attempt = (lost.value?.attempt ?? 0) + 1
  if (attempt > MAX_RETRIES) { lost.value = null; gave.value = true; error.value = err; return }
  lost.value = { attempt, at: Date.now() + retryDelay(attempt) }
  if (retryTimer) clearTimeout(retryTimer)
  retryTimer = setTimeout(() => void load(), retryDelay(attempt))
}
function stopRetry(): void {
  if (retryTimer) clearTimeout(retryTimer)
  lost.value = null
  gave.value = true
}

function applyWhere(): void {
  const w = parseWhere(whereText.value)
  const o = parseOrderBy(orderText.value)
  whereError.value = w.ok ? '' : w.error
  orderError.value = o.ok ? '' : o.error
  if (!w.ok || !o.ok) return
  filters.value = w.value
  sorts.value = o.value
  offset.value = 0
  void load()
}

function setSorts(s: Sort[]): void {
  sorts.value = s
  orderText.value = formatOrderBy(s)
  orderError.value = ''
  offset.value = 0
  void load()
}
function setFilters(f: Filter[]): void {
  filters.value = f
  whereText.value = formatWhere(f)
  whereError.value = ''
  offset.value = 0
  void load()
}
function clearFilters(): void { setFilters([]) }

function go(delta: number): void {
  offset.value = Math.max(0, offset.value + delta * limit.value)
  void load()
}

// --- edit -------------------------------------------------------------------

function valuesOf(r: RowRef): CellValue[] | null {
  return r.kind === 'row' ? rows.value[r.index] ?? null : null
}

function onEdit(r: RowRef, column: string, value: CellValue): void {
  if (readOnly.value) return
  if (r.kind === 'insert') setInsertCell(buffer, r.id, column, value)
  else {
    const vals = valuesOf(r)
    if (vals) setCell(buffer, columns.value, vals, column, value)
  }
}

function addRow(): void {
  if (readOnly.value || !page.value) return
  addInsert(buffer)
  // Baris baru selalu di atas (indeks tampilan 0).
  const first = columns.value.findIndex((c) => !hidden.value.includes(c.name) && !c.autoIncrement && c.editable)
  const visible = columns.value.filter((c) => !hidden.value.includes(c.name))
  const col = Math.max(0, visible.findIndex((c) => c.name === columns.value[first]?.name))
  selected.value = [0]
  void nextTick(() => grid.value?.editAt({ row: 0, col }))
}

function deleteRows(): void {
  if (readOnly.value) return
  const refs = selected.value.map((i) => grid.value?.viewRow(i)?.ref).filter((x): x is RowRef => !!x)
  if (!refs.length) { toast('Select rows first. Click the row number, Shift or Ctrl click for more.'); return }
  const existing = refs.filter((r): r is { kind: 'row'; index: number } => r.kind === 'row').map((r) => rows.value[r.index])
  const allDeleted = existing.length > 0 && existing.every((v) => isDeleted(buffer, columns.value, v))
  for (const r of refs) {
    if (r.kind === 'insert') removeInsert(buffer, r.id)
    else if (allDeleted) toggleDelete(buffer, columns.value, rows.value[r.index])
    else markDeleted(buffer, columns.value, rows.value[r.index])
  }
  selected.value = []
}

function discard(): void {
  Object.assign(buffer, emptyBuffer())
  viewer.value = null
}

async function save(sqlOnly = false): Promise<void> {
  if (!summary.value.total) { toast('No changes to save.'); return }
  if (!sqlOnly && locked.value && !(await requestUnlock(connId))) return
  preview.value = sqlOnly ? 'sql' : 'save'
}

function applied(r: ApplyResult): void {
  preview.value = null
  discard()
  toast(`Saved to ${table.name}: ${r.affected} row${r.affected === 1 ? '' : 's'} changed by ${r.statements} statement${r.statements === 1 ? '' : 's'} in ${r.ms} ms.`)
  void load()
}

// --- panel sel ----------------------------------------------------------------

const viewerData = computed(() => {
  const v = viewer.value
  if (!v || !page.value) return null
  const ci = columns.value.findIndex((c) => c.name === v.column)
  if (ci < 0) return null
  const col = columns.value[ci]
  if (v.ref.kind === 'insert') {
    const id = v.ref.id
    const ins = buffer.inserts.find((x) => x.id === id)
    if (!ins) return null
    return { column: col, value: ins.values[col.name] ?? null, key: null, label: 'new row', editable: !readOnly.value && col.editable }
  }
  const vals = rows.value[v.ref.index]
  if (!vals) return null
  const key = rowKey(columns.value, vals)
  const pending = key ? buffer.updates[keyId(key)]?.values[col.name] : undefined
  return { column: col, value: pending !== undefined ? pending : vals[ci] ?? null, key, label: `row ${offset.value + v.ref.index + 1}`, editable: !readOnly.value && col.editable }
})

function openCell(r: RowRef, column: string): void {
  viewer.value = { ref: r, column }
}

watch(active, (a) => {
  // Panel terbuka mengikuti sel aktif.
  if (!viewer.value || !a) return
  const vr = grid.value?.viewRow(a.row)
  const col = columns.value.filter((c) => !hidden.value.includes(c.name))[a.col]
  if (vr && col) viewer.value = { ref: vr.ref, column: col.name }
})

// --- menu header (filter cepat, KD-D3) --------------------------------------------

function headerMenu(column: string, x: number, y: number): void {
  const a = active.value
  const visible = columns.value.filter((c) => !hidden.value.includes(c.name))
  let value: CellValue | undefined
  if (a && visible[a.col]?.name === column) {
    const vr = grid.value?.viewRow(a.row)
    const ci = columns.value.findIndex((c) => c.name === column)
    if (vr && ci >= 0) value = grid.value?.cellValue(a.row, ci)
  }
  const has = value !== undefined && value !== null && typeof value !== 'object'
  const v = has ? String(value) : ''
  const shown = has ? (v.length > 24 ? v.slice(0, 24) + '…' : v) : '…'
  const q = (s: string) => quoteValue(s)
  const filterOr = (op: Filter['op']) => {
    if (has) setFilters(withFilter(filters.value, { column, op, value: v }))
    else chosenFilter.value = { column, op, value: '' }
  }
  const items: MenuItem[] = [
    { label: has ? `= ${q(shown)}` : 'Equals…', run: () => filterOr('eq') },
    { label: has ? `!= ${q(shown)}` : 'Does not equal…', run: () => filterOr('ne') },
    { label: has ? `LIKE '%${shown}%'` : 'Contains…', run: () => filterOr('contains') },
    { label: has ? `NOT LIKE '%${shown}%'` : 'Does not contain…', run: () => filterOr('notContains') },
    { label: 'IS NULL', run: () => setFilters(withFilter(filters.value, { column, op: 'null', value: null })) },
    { label: 'IS NOT NULL', run: () => setFilters(withFilter(filters.value, { column, op: 'notNull', value: null })) },
  ]
  if (filters.value.some((f) => f.column === column)) items.push({ label: `Remove filter on ${column}`, run: () => setFilters(filters.value.filter((f) => f.column !== column)) })
  items.push(
    { label: '', sep: true },
    { label: 'Sort ascending', run: () => setSorts([{ column, desc: false }]) },
    { label: 'Sort descending', run: () => setSorts([{ column, desc: true }]) },
    { label: 'Hide column', disabled: columns.value.length - hidden.value.length <= 1, run: () => { hidden.value = [...hidden.value, column]; active.value = null } },
  )
  if (hidden.value.length) items.push({ label: `Show ${hidden.value.length} hidden column${hidden.value.length === 1 ? '' : 's'}`, run: () => { hidden.value = [] } })
  items.push({ label: 'Copy column values', run: () => copyColumn(column) })
  menu.value = { x, y, items, label: `Column ${column}` }
}

/** Tulis kondisi ke WHERE dan taruh kursor di dalam tanda kutip. */


function copyColumn(column: string): void {
  const ci = columns.value.findIndex((c) => c.name === column)
  void copyText(rows.value.map((r) => { const v = r[ci]; return v === null ? 'NULL' : typeof v === 'object' ? editText(v) : String(v) }).join('\n'), `Copied ${rows.value.length} values of ${column}.`)
}

function closeMenu(): void {
  menu.value = null
  grid.value?.focus()
}

// --- perintah tab ------------------------------------------------------------------

function register(): void {
  tabCommands.set(props.tab.id, {
    save: () => void save(),
    discard,
    refresh: () => void load(),
    addRow,
    deleteRows,
    exportData: () => { if (page.value) exporting.value = true },
    pending: () => summary.value.total,
    dispose: stopSearch,
  })
}

onMounted(async () => {
  register()
  await load()
  const text = props.tab.foundText
  if (text && page.value) {
    const numeric = Number.isFinite(Number(text))
    const names = numeric ? columns.value.filter(c => ['text', 'number'].includes(searchType(c.type))).map(c => c.name) : []
    await applySearch({ text, columns: names })
  }
  if (props.tab.openExport && page.value) { exporting.value = true; props.tab.openExport = false }
})
onActivated(() => {
  register()
  if (props.tab.openExport && page.value) { exporting.value = true; props.tab.openExport = false }
})
watch(() => summary.value.total, (n) => { db.pending[props.tab.id] = n }, { immediate: true })
onBeforeUnmount(() => { stopSearch(); if (retryTimer) clearTimeout(retryTimer) })

function onEsc(e: KeyboardEvent): void {
  if (viewer.value && e.key === 'Escape') { e.stopPropagation(); viewer.value = null; grid.value?.focus() }
}
</script>

<template>
  <div class="tt" @keydown="onEsc">
    <div v-if="table.kind === 'table'" class="dq-toolbar">
      <strong>Data</strong>
      <button class="kd-btn quiet sm" type="button" @click="tab.embedded ? emit('structure') : openStructure(connId, table)">Structure</button>
    </div>
    <div v-if="conn?.production && locked" class="kd-banner err">
      <div class="bx">
        <span class="bt">{{ conn.name }} is a production connection. Writes are locked.</span>
        <span class="bm">Cell edits, Row, Delete, Truncate and Drop are off. Reading and Export work.</span>
      </div>
      <button type="button" class="kd-btn sm danger" @click="requestUnlock(connId)">Unlock writes</button>
    </div>
    <div v-if="lost" class="kd-banner err" role="status">
      <div class="bx">
        <span class="bt">Lost connection to {{ conn?.name }}</span>
        <span class="bm kd-row"><span class="kd-spin" aria-hidden="true"></span>Reconnecting in {{ reconnectIn }} s, attempt {{ lost.attempt }} of {{ MAX_RETRIES }}. {{ summary.total ? `Your ${changesLabel(summary.total)} stay here and are not sent until the connection is back.` : '' }}</span>
      </div>
      <button type="button" class="kd-btn sm quiet" @click="stopRetry">Stop trying</button>
    </div>

    <div v-if="tab.embedded" class="dq-toolbar">
      <label class="kd-row">Filter column <select class="kd-input" aria-label="Filter column" @change="(e) => { const column = (e.target as HTMLSelectElement).value; if (column) chosenFilter = { column, op: 'eq', value: '' }; (e.target as HTMLSelectElement).value = '' }">
        <option value="">Add filter…</option><option v-for="column in columns" :key="column.name">{{ column.name }}</option>
      </select></label>
      <button v-for="filter in filters" :key="JSON.stringify(filter)" type="button" class="kd-btn sm"
        :title="`Remove filter on ${filter.column}`" @click="setFilters(filters.filter((item) => item !== filter))">{{ formatWhere([filter]) }} ×</button>
      <span v-if="sorts.length" class="kd-help">Sorted by {{ sorts.map((sort) => sort.column + (sort.desc ? ' descending' : ' ascending')).join(', ') }}</span>
    </div>
    <div class="tt-tb">
      <label v-if="!tab.embedded" class="tt-cl" :class="{ bad: whereError }">
        <b>WHERE</b>
        <input v-model="whereText" type="text" spellcheck="false" aria-label="WHERE" placeholder="status = 'open' AND amount > 10" :aria-invalid="!!whereError" @keydown.enter.prevent="applyWhere" />
        <button v-if="filters.length" type="button" class="kd-ib sm" aria-label="Clear filter" title="Clear filter" @click="clearFilters"><Icon name="x" :size="12" /></button>
      </label>
      <label v-if="!tab.embedded" class="tt-cl ob" :class="{ bad: orderError }">
        <b>ORDER BY</b>
        <input v-model="orderText" type="text" spellcheck="false" aria-label="ORDER BY" placeholder="id DESC" :aria-invalid="!!orderError" @keydown.enter.prevent="applyWhere" />
      </label>
      <button type="button" class="kd-btn sm" title="Run again (F5)" @click="tab.embedded ? load() : applyWhere"><Icon name="refresh" />Refresh</button>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn sm quiet" :disabled="readOnly || !page" :title="locked ? 'Writes are locked on production' : readOnlyReason ?? 'Add a row'" @click="addRow"><Icon name="plus" />Row</button>
      <button type="button" class="kd-btn sm quiet" :disabled="readOnly || !page" :title="locked ? 'Writes are locked on production' : 'Mark selected rows for delete (Delete)'" @click="deleteRows"><Icon name="trash" />Delete</button>
      <button v-if="table.kind === 'table' && !tab.embedded" type="button" class="kd-btn sm quiet" :disabled="!page" @click="openDatabaseTool('tabularImport', { connectionId: connId, database: table.database }, null, table)">Import…</button>
      <button type="button" class="kd-btn sm quiet" :disabled="!page" @click="exporting = true"><Icon name="export" />Export</button>
    </div>
    <p v-if="whereError || orderError" class="tt-err" role="alert">{{ whereError || orderError }}</p>
    <p v-if="readOnlyReason" class="tt-note"><Icon name="lock" :size="12" />Read-only: {{ readOnlyReason }}</p>
    <p v-else-if="table.kind === 'view'" class="tt-note"><Icon name="lock" :size="12" />Read-only: {{ table.name }} is a view.</p>

    <TableSearch
      ref="searchBar" :grid="grid" :columns="columns" :selected="selected" :active-column="active?.col" :applied="search" :initial="tab.foundText ?? ''"
      :total="total" :rows="rows.length" :busy="loading" :running="!!runningKey" :error="searchError"
      :read-only="readOnly || !columns.some(c => c.primaryKey)" :modal="!!(db.dialog || preview || exporting || chosenFilter || menu)"
      @apply="applySearch" @stop="stopSearch" @dismiss="searchError = ''"
    />
    <div class="tt-body">
      <div v-if="error && !page" class="kd-empty">
        <ErrorState :error="error" :subject="table.name" :context="`Load rows of ${table.name} on ${conn?.name}`" :conn="conn" :busy="loading" @retry="load" @unlocked="load" />
      </div>
      <div v-else-if="!page" class="tt-skel" aria-busy="true" aria-label="Loading rows">
        <div v-for="i in 10" :key="i" class="kd-skel"><span v-for="j in 5" :key="j" class="skeleton" :style="{ width: 50 + ((i * j * 17) % 70) + 'px', height: '10px' }"></span></div>
      </div>
      <template v-else>
        <div class="tt-gridcol">
          <div v-if="error" class="kd-banner err" role="alert">
            <div class="bx"><span class="bt">{{ gave ? `Still no connection to ${conn?.name}` : "Couldn't load rows" }}</span><span class="bm kd-mono">{{ error.message }}</span></div>
            <button type="button" class="kd-btn sm" @click="load">{{ gave ? 'Reconnect' : 'Retry' }}</button>
          </div>
          <div v-if="!rows.length && !buffer.inserts.length" class="kd-empty">
            <template v-if="search">
              <h3>No rows match this search</h3>
              <button type="button" class="kd-btn sm" @click="applySearch()">Remove search filter</button>
            </template>
            <template v-else-if="filters.length">
              <h3>No rows match this filter</h3>
              <p class="kd-mono">{{ formatWhere(filters) }}</p>
              <button type="button" class="kd-btn sm" @click="clearFilters">Clear filter</button>
            </template>
            <template v-else-if="offset > 0">
              <h3>No more rows</h3>
              <button type="button" class="kd-btn sm" @click="offset = 0; load()">Back to the first page</button>
            </template>
            <template v-else>
              <h3>{{ table.name }} has no rows</h3>
              <button v-if="!readOnly" type="button" class="kd-btn sm" @click="addRow"><Icon name="plus" />Add a row</button>
            </template>
          </div>
          <DataGrid
            v-else ref="grid" :marks="searchBar?.marks" v-model:selected="selected" v-model:active="active" :columns="columns" :rows="rows" :buffer="buffer" :sorts="sorts"
            :read-only="readOnly" :offset="offset" :hidden="hidden" :focus-column="tab.focusColumn"
            @edit="onEdit" @sort="(c, m) => setSorts(toggleSort(sorts, c, m))" @header-menu="headerMenu" @open-cell="openCell" @delete-rows="deleteRows"
          />
        </div>
        <CellViewer
          v-if="viewerData" :conn-id="connId" :table="table" :column="viewerData.column" :value="viewerData.value" :row-key="viewerData.key"
          :row-label="viewerData.label" :editable="viewerData.editable"
          @apply="(v) => { onEdit(viewer!.ref, viewer!.column, v); viewer = null; grid?.focus() }" @close="viewer = null; grid?.focus()"
        />
      </template>
    </div>

    <div v-if="summary.total" class="tt-pend" role="status">
      <span class="kd-chip warn">{{ changesLabel(summary.total) }} pending</span>
      <span class="kd-help">{{ summaryText(summary) }} · nothing written yet</span>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn sm quiet" @click="discard">Discard</button>
      <button v-if="!tab.embedded" type="button" class="kd-btn sm" @click="save(true)">Preview SQL</button>
      <button type="button" class="kd-btn sm pri" title="Save changes (Ctrl S)" @click="save()">{{ tab.embedded ? 'Review SQL' : 'Save changes' }}</button>
    </div>

    <div class="tt-foot">
      <button v-if="page" type="button" class="tt-sql" title="Open SQL in a query tab" @click="showQuery(page.sql)">{{ page.sql }}</button>
      <button v-if="page" type="button" class="kd-btn sm quiet" @click="copyText(page.sql, 'SQL copied.')">Copy SQL</button>
      <span class="kd-sp"></span>
      <span v-if="loading && page" class="kd-spin" aria-label="Loading"></span>
      <span v-if="page" class="kd-help">
        {{ total !== null ? `${total.toLocaleString()} row${total === 1 ? '' : 's'}` : `rows ${offset + 1} to ${offset + rows.length}` }} · {{ page.ms }} ms
      </span>
      <button type="button" class="kd-btn sm" :disabled="offset === 0 || loading" @click="go(-1)">Previous</button>
      <button type="button" class="kd-btn sm" :disabled="!hasNext || loading" @click="go(1)">Next</button>
      <select v-model.number="limit" class="kd-input tt-lim" aria-label="Rows per page" @change="offset = 0; load()">
        <option :value="100">100 / page</option>
        <option :value="200">200 / page</option>
        <option :value="500">500 / page</option>
      </select>
    </div>

    <ChangesPreview
      v-if="preview" :conn-id="connId" :table="table" :changes="toChanges(buffer)" :columns="columns" :preview-only="preview === 'sql'"
      @close="preview = null" @applied="applied"
    />
    <ExportModal
      v-if="exporting && page && conn" :conn-id="connId" :kind="conn.kind" :table="table" :query="query" :columns="columns" :rows="rows" :total="total"
      @close="exporting = false"
    />
    <Modal v-if="chosenFilter" :title="`Filter ${chosenFilter.column}`" @close="chosenFilter = null">
      <form class="kd-dbody" @submit.prevent="applyFilter">
        <label class="kd-f">Operator
          <select v-model="chosenFilter.op" class="kd-input">
            <option value="eq">Equals</option><option value="ne">Does not equal</option>
            <option value="lt">Less than</option><option value="le">Less than or equal</option>
            <option value="gt">Greater than</option><option value="ge">Greater than or equal</option>
            <option value="contains">Contains</option><option value="notContains">Does not contain</option>
            <option value="null">Is NULL</option><option value="notNull">Is not NULL</option>
          </select>
        </label>
        <label v-if="chosenFilter.op !== 'null' && chosenFilter.op !== 'notNull'" class="kd-f">Filter value <input v-model="chosenFilter.value" class="kd-input" data-autofocus aria-label="Filter value" /></label>
        <button type="submit" class="kd-btn sm pri">Apply filter</button>
      </form>
    </Modal>
    <ContextMenu v-if="menu" :items="menu.items" :x="menu.x" :y="menu.y" :label="menu.label" @close="closeMenu" />
  </div>
</template>

<style scoped>
.tt { flex: 1; min-height: 0; display: flex; flex-direction: column; }
.tt-tb { display: flex; align-items: center; gap: 6px; padding: 8px 12px; border-bottom: 1px solid var(--border); flex-wrap: wrap; }
.tt-cl { display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 4px 0 8px; border-radius: var(--radius-xs); border: 1px solid var(--border-strong); background: var(--bg); flex: 1 1 260px; min-width: 180px; max-width: 520px; }
.tt-cl.ob { flex: 0 1 220px; min-width: 150px; }
.tt-cl:focus-within { outline: 2px solid var(--accent); outline-offset: -1px; }
.tt-cl.bad { border-color: var(--red); }
.tt-cl b { font: 600 11px var(--font-sans); color: var(--muted); white-space: nowrap; }
.tt-cl input { flex: 1; min-width: 0; border: 0; background: none; color: var(--text); font: 12px var(--font-mono); height: 26px; padding: 0 4px; outline: none; }
.tt-cl .kd-ib { width: 20px; height: 20px; }
.tt-err { margin: 0; padding: 6px 12px; font-size: 12px; color: var(--red); border-bottom: 1px solid var(--border); }
.tt-note { margin: 0; padding: 6px 12px; font-size: 12px; color: var(--muted); border-bottom: 1px solid var(--border); display: flex; align-items: center; gap: 6px; }
.tt-body { flex: 1; min-height: 0; display: flex; }
.tt-gridcol { flex: 1; min-width: 0; display: flex; flex-direction: column; }
.tt-skel { flex: 1; padding: 10px 12px; display: flex; flex-direction: column; gap: 4px; }
.tt-skel .kd-skel { gap: 14px; }
.tt-pend { display: flex; align-items: center; gap: 8px; padding: 8px 12px; border-top: 1px solid rgba(240, 198, 116, .4); background: rgba(240, 198, 116, .06); flex-wrap: wrap; }
.tt-foot { display: flex; align-items: center; gap: 8px; padding: 6px 12px; border-top: 1px solid var(--border); font-size: 12px; color: var(--muted); }
.tt-sql { font: 12px var(--font-mono); color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; border: 0; background: none; padding: 0; text-align: left; min-width: 0; flex: 0 1 auto; }
.tt-sql:hover { color: var(--text); text-decoration: underline; }
.tt-sql:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.tt-lim { width: auto; height: 26px; font-size: 12px; }
</style>
