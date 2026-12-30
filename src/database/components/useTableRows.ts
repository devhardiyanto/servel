import { computed, onBeforeUnmount, reactive, ref } from 'vue'
import { searchType } from '../tableSearch'
import { type CellPos } from './DataGrid.vue'
import {
  asDbError, dbQueryCancel, dbStructure, dbRows, type DbError, type RowsPage, type RowsQuery,
  type Sort, type TableRef, type Filter,
} from '../api'
import { nonFinite } from '../cells'
import { emptyBuffer, summarize } from '../editBuffer'
import { formatOrderBy, formatWhere, parseOrderBy, parseWhere, withFilter } from '../filterText'
import { confirm, connById, db, toast, writesLocked, type Tab } from '../store'
import { MAX_RETRIES, retryDelay } from '../timing'

export function useTableRows(props: { tab: Tab }) {
  const connId = props.tab.connId!
  const table = props.tab.table as TableRef
  const conn = computed(() => connById(connId))

  const limit = ref(200)
  const offset = ref(0)
  const sorts = ref<Sort[]>(props.tab.foundSorts ?? [])
  const filters = ref<Filter[]>(props.tab.foundFilters ?? [])
  const chosenFilter = ref<{ column: string; op: Filter['op']; value: string } | null>(null)
  function applyFilter(): void {
    const f = chosenFilter.value
    if (f) {
      const value = f.op === 'null' || f.op === 'notNull' ? null : f.value
      setFilters(withFilter(filters.value, { ...f, value, ...(value !== null && nonFinite(value) ? { float: true } : {}) }))
    }
    chosenFilter.value = null
  }
  const whereText = ref(formatWhere(filters.value))
  const orderText = ref(formatOrderBy(sorts.value))
  const whereError = ref('')
  const orderError = ref('')

  const page = ref<RowsPage | null>(null)
  const loading = ref(false)
  const error = ref<DbError | null>(null)
  const buffer = reactive(emptyBuffer())
  const selected = ref<number[]>([])
  const active = ref<CellPos | null>(null)
  const lost = ref<{ attempt: number; at: number } | null>(null)
  const gave = ref(false)
  const locked = computed(() => writesLocked(connId))
  const readOnlyReason = computed(() => page.value?.readOnlyReason ?? null)
  const readOnly = computed(() => !!readOnlyReason.value || locked.value || table.kind === 'view')
  const summary = computed(() => summarize(buffer))
  const columns = computed(() => page.value?.columns ?? [])
  const rows = computed(() => page.value?.rows ?? [])
  type Search = NonNullable<RowsQuery['search']>
  const search = ref<Search>()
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

  onBeforeUnmount(() => { stopSearch(); if (retryTimer) clearTimeout(retryTimer) })

  return {
    connId, table, conn, limit, offset, sorts, filters, chosenFilter, applyFilter, whereText,
    orderText, whereError, orderError, page, loading, error, buffer, selected, active, lost, gave,
    locked, readOnlyReason, readOnly, summary, columns, rows, search, searchError, runningKey, query,
    total, hasNext, reconnectIn, stopSearch, applySearch, load, stopRetry, applyWhere, setSorts,
    setFilters, clearFilters, go,
  }
}
