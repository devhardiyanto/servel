<script setup lang="ts">
import { historyTime } from '../historyFormat'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { asDbError, dbQueryHistory, dbQueryHistoryClear, type DbError, type QueryHistoryEntry, type QuerySnippet } from '../api'
import { confirm, connById, copyText, currentConn, db, openQueryTab, toast } from '../store'
import { loadQueryPreferences, queryPreferences, saveQueryPreferences } from '../queryState'
import Icon from './Icon.vue'

const props = defineProps<{ view: 'history' | 'snippets' }>()
const filter = ref('')
const connFilter = ref('')
const rows = ref<QueryHistoryEntry[]>([])
const selected = ref<QueryHistoryEntry>()
const loading = ref(false)
const saving = ref(false)
const error = ref('')
const editRetention = ref(false)
const retention = ref(1000)
const draft = ref<QuerySnippet | null>(null)
const editing = ref<number | null>(null)
let generation = 0
let off: UnlistenFn | undefined
let disposed = false
const matches = computed(() => rows.value.filter((row) => row.sql.toLowerCase().includes(filter.value.trim().toLowerCase())))
const visibleCount = ref(100)
const visible = computed(() => matches.value.slice(0, visibleCount.value))

async function load(): Promise<void> {
  const request = ++generation
  loading.value = true
  error.value = ''
  try {
    if (props.view === 'history') {
      const entries = await dbQueryHistory(connFilter.value || null)
      if (request === generation) {
        rows.value = entries
        const old = selected.value
        selected.value = old && entries.find((row) => row.time === old.time && row.connectionId === old.connectionId && row.sql === old.sql)
      }
    }
    await loadQueryPreferences()
    if (!editRetention.value) retention.value = queryPreferences.value.retention
  } catch (e) { if (request === generation) error.value = asDbError(e).message }
  finally { if (request === generation) loading.value = false }
}

watch(() => props.view, () => { error.value = ''; void load() }, { immediate: true })
watch(connFilter, () => { selected.value = undefined; visibleCount.value = 100; void load() })
watch(filter, () => { selected.value = undefined; visibleCount.value = 100 })
onMounted(async () => {
  const unlisten = await listen<DbError | null>('kova-db-query-history-changed', (event) => {
    if (event.payload) toast(event.payload.message)
    else if (props.view === 'history') void load()
  })
  if (disposed) unlisten()
  else off = unlisten
})
onBeforeUnmount(() => { disposed = true; generation++; off?.() })

async function clear(): Promise<void> {
  const id = connFilter.value || null
  const target = id ? connById(id)?.name ?? 'this connection' : 'all connections'
  if (!(await confirm({ title: 'Clear query history?', body: `Delete the saved history for ${target}.`, action: 'Clear history', danger: true }))) return
  try {
    await dbQueryHistoryClear(id)
    selected.value = undefined
    await load()
  } catch (e) { error.value = asDbError(e).message }
}

async function save(snippets = queryPreferences.value.snippets, limit = queryPreferences.value.retention, confirmWrites = queryPreferences.value.confirmWrites): Promise<boolean> {
  if (saving.value) return false
  saving.value = true
  error.value = ''
  try {
    await saveQueryPreferences({ retention: limit, snippets, confirmWrites })
    return true
  } catch (e) { error.value = asDbError(e).message; return false }
  finally { saving.value = false }
}

async function saveLimit(): Promise<void> {
  if (await save(undefined, retention.value)) { editRetention.value = false; await load() }
}

function edit(index: number | null): void {
  editing.value = index
  draft.value = index === null ? { prefix: '', body: '', enabled: true } : { ...queryPreferences.value.snippets[index] }
}

async function saveSnippet(): Promise<void> {
  if (!draft.value) return
  const snippets = [...queryPreferences.value.snippets]
  if (editing.value === null) snippets.push({ ...draft.value, prefix: draft.value.prefix.trim() })
  else snippets[editing.value] = { ...draft.value, prefix: draft.value.prefix.trim() }
  if (await save(snippets)) draft.value = null
}

function toggle(index: number): void {
  void save(queryPreferences.value.snippets.map((s, i) => i === index ? { ...s, enabled: !s.enabled } : s))
}

async function removeSnippet(): Promise<void> {
  const index = editing.value
  if (index === null || !(await confirm({ title: 'Delete this snippet?', body: 'The snippet will be removed from autocomplete.', action: 'Delete snippet', danger: true }))) return
  if (await save(queryPreferences.value.snippets.filter((_, i) => i !== index))) draft.value = null
}
</script>

<template>
  <aside id="da-side" class="dq-side" :aria-label="view === 'history' ? 'Query history' : 'Snippets'">
    <header class="dq-side-header">
      <strong>{{ view === 'history' ? 'Query history' : 'Snippets' }}</strong><span class="kd-sp"></span>
      <button v-if="view === 'history'" type="button" class="kd-btn quiet sm" aria-label="Clear history" title="Clear history" :disabled="!rows.length" @click="clear"><Icon name="trash" /></button>
      <button v-else type="button" class="kd-btn quiet sm" @click="edit(null)">New snippet</button>
    </header>
    <div v-if="error" class="dq-notice" role="alert">{{ error }} <button class="kd-btn sm" type="button" @click="load">Retry</button></div>
    <div v-if="view === 'history'" class="dq-side-fields">
      <input v-model="filter" class="kd-input" placeholder="Search SQL" aria-label="Search history">
      <select v-model="connFilter" class="kd-input" aria-label="Filter by connection">
        <option value="">All connections</option>
        <option v-if="currentConn()" :value="currentConn()?.id">This connection ({{ currentConn()?.name }})</option>
        <option v-for="c in db.connections.filter((c) => c.id !== currentConn()?.id)" :key="c.id" :value="c.id">{{ c.name }}</option>
      </select>
    </div>
    <div v-if="view === 'history'" class="dq-side-list">
      <div v-if="loading && !rows.length" class="dq-side-fields" role="status">Loading history…</div>
      <div v-else-if="!matches.length" class="dq-side-fields">{{ filter ? 'No matching statements.' : 'No query history.' }}</div>
      <template v-for="(row, index) in visible" :key="`${row.time}:${index}`">
        <button type="button" class="dq-history-entry" :aria-expanded="selected === row" @click="selected = selected === row ? undefined : row">
          <span class="dq-history-sql">{{ row.sql }}</span>
          <small><span :class="row.ok ? 'dq-ok' : 'dq-bad'">{{ row.ok ? 'OK' : 'Failed' }}</span> · <span :title="new Date(row.time).toLocaleString()">{{ historyTime(row.time) }}</span> · {{ row.ms }} ms<span v-if="row.rows !== null"> · {{ row.rows }} rows</span></small>
        </button>
        <div v-if="selected === row" class="dq-side-fields">
          <small>{{ connById(row.connectionId)?.name }} · {{ row.database || 'Default database' }}</small>
          <pre>{{ row.sql }}</pre>
          <button type="button" class="kd-btn sm" @click="openQueryTab(row.sql, row.connectionId, row.database)">Open in new tab</button>
          <button type="button" class="kd-btn quiet sm" @click="copyText(row.sql)">Copy SQL</button>
        </div>
      </template>
      <button v-if="visible.length < matches.length" type="button" class="kd-btn sm" @click="visibleCount += 100">Show more</button>
    </div>
    <footer v-if="view === 'history'" class="dq-side-fields dq-side-footer">
      <label class="dq-check"><input type="checkbox" :checked="queryPreferences.confirmWrites" :disabled="saving"
        @change="save(undefined, undefined, ($event.target as HTMLInputElement).checked)"> Confirm writes</label>
      <form v-if="editRetention" class="dq-side-fields" @submit.prevent="saveLimit">
        <label for="dq-retention">Queries per connection</label>
        <input id="dq-retention" v-model.number="retention" class="kd-input" type="number" min="0" max="5000" required>
        <button class="kd-btn sm" type="submit" :disabled="saving">Save retention</button>
      </form>
      <template v-else>
        <span>{{ queryPreferences.retention ? `Keeps the last ${queryPreferences.retention} queries per connection` : 'History is off' }}</span>
        <button class="kd-btn quiet sm" type="button" @click="editRetention = true">Change</button>
      </template>
    </footer>
    <div v-else class="dq-side-list">
      <p v-if="!queryPreferences.snippets.length && !loading" class="dq-side-fields">No snippets. Add a prefix to insert SQL with Tab.</p>
      <div v-for="(snippet, index) in queryPreferences.snippets" :key="snippet.prefix" class="dq-snippet">
        <button class="kd-btn quiet sm" type="button" @click="edit(index)">{{ snippet.prefix }}</button>
        <label><input type="checkbox" :checked="snippet.enabled" :disabled="saving" @change="toggle(index)"> Active</label>
      </div>
      <form v-if="draft" class="dq-side-fields" @submit.prevent="saveSnippet">
        <label for="dq-prefix">Prefix</label>
        <input id="dq-prefix" v-model="draft.prefix" class="kd-input" pattern="[a-zA-Z0-9_\-]+" maxlength="64" required>
        <label for="dq-snippet-body">SQL</label>
        <textarea id="dq-snippet-body" v-model="draft.body" class="kd-input mono" rows="6" required></textarea>
        <label><input v-model="draft.enabled" type="checkbox"> Active</label>
        <button class="kd-btn pri sm" type="submit" :disabled="saving">Save snippet</button>
        <button class="kd-btn sm" type="button" @click="draft = null">Cancel</button>
        <button v-if="editing !== null" class="kd-btn sm danger" type="button" @click="removeSnippet">Delete snippet</button>
      </form>
    </div>
  </aside>
</template>
