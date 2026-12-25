<script setup lang="ts">
import { historyTime } from '../historyFormat'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { asDbError, dbQueryHistory, dbQueryHistoryClear, type DbError, type QueryHistoryEntry, type QuerySnippet } from '../api'
import { confirm, connById, copyText, currentConn, openQueryTab, toast } from '../store'
import { loadQueryPreferences, queryPreferences, saveQueryPreferences } from '../queryState'
import Icon from './Icon.vue'

const props = defineProps<{ view: 'history' | 'snippets' }>()
const filter = ref('')
// Riwayat koneksi yang sedang dipakai; tanpa koneksi, semuanya (KD-Q2).
const everywhere = ref(false)
const connFilter = computed(() => everywhere.value ? '' : currentConn()?.id ?? '')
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
const activeSnippets = computed(() => queryPreferences.value.snippets.filter((s) => s.enabled).length)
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

async function save(snippets = queryPreferences.value.snippets, limit = queryPreferences.value.retention): Promise<boolean> {
  if (saving.value) return false
  saving.value = true
  error.value = ''
  try {
    await saveQueryPreferences({ retention: limit, snippets })
    return true
  } catch (e) { error.value = asDbError(e).message; return false }
  finally { saving.value = false }
}

async function saveLimit(): Promise<void> {
  if (await save(undefined, retention.value)) { editRetention.value = false; await load() }
}

function edit(index: number | null): void {
  editing.value = index
  draft.value = index === null ? { prefix: '', name: '', body: '', enabled: true } : { ...queryPreferences.value.snippets[index] }
}

async function saveSnippet(): Promise<void> {
  if (!draft.value) return
  const snippets = [...queryPreferences.value.snippets]
  if (editing.value === null) snippets.push({ ...draft.value, prefix: draft.value.prefix.trim(), name: draft.value.name.trim() })
  else snippets[editing.value] = { ...draft.value, prefix: draft.value.prefix.trim(), name: draft.value.name.trim() }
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
      <b>{{ view === 'history' ? 'Query history' : 'Snippets' }}</b>
      <span v-if="view === 'snippets' && queryPreferences.snippets.length" class="kd-help">{{ activeSnippets }} of {{ queryPreferences.snippets.length }} in completion</span><span class="kd-sp"></span>
      <button v-if="view === 'history'" type="button" class="kd-ib" aria-label="Clear history" title="Clear history" :disabled="!rows.length" @click="clear"><Icon name="trash" /></button>
      <button v-else type="button" class="kd-ib" aria-label="New snippet" title="New snippet" @click="edit(null)"><Icon name="plus" /></button>
    </header>
    <div v-if="error" class="dq-notice" role="alert">{{ error }} <button class="kd-btn sm" type="button" @click="load">Retry</button></div>
    <template v-if="view === 'history'">
      <div class="dq-side-fields">
        <label class="dq-find"><Icon name="search" /><input v-model="filter" type="search" placeholder="Search SQL" aria-label="Search history"></label>
        <div class="kd-seg" role="group" aria-label="History of">
          <button type="button" :aria-pressed="!everywhere" :disabled="!currentConn()" :title="currentConn()?.name" @click="everywhere = false">This connection</button>
          <button type="button" :aria-pressed="everywhere" @click="everywhere = true">All</button>
        </div>
      </div>
      <div class="dq-side-list">
        <p v-if="loading && !rows.length" class="dq-side-note" role="status">Loading history…</p>
        <p v-else-if="!matches.length" class="dq-side-note">{{ filter ? 'No matching statements.' : 'No query history.' }}</p>
        <div v-for="(row, index) in visible" :key="`${row.time}:${index}`" class="dq-history" :class="{ on: selected === row }">
          <button type="button" class="dq-history-entry" :aria-expanded="selected === row" :title="row.sql" @click="selected = selected === row ? undefined : row">
            <Icon :name="row.ok ? 'check' : 'error'" :class="row.ok ? 'dq-ok' : 'dq-bad'" /><span class="sr-only">{{ row.ok ? 'Succeeded' : 'Failed' }}</span>
            <span class="dq-history-sql">{{ row.sql }}</span>
            <small><span :title="new Date(row.time).toLocaleString()">{{ historyTime(row.time) }}</span><span>{{ row.ms }} ms</span><span v-if="row.rows !== null">{{ row.rows.toLocaleString('en-US') }} row{{ row.rows === 1 ? '' : 's' }}</span><span v-if="row.error" class="dq-bad" :title="row.error">{{ row.error }}</span></small>
          </button>
          <div v-if="selected === row" class="dq-history-acts">
            <small v-if="everywhere">{{ connById(row.connectionId)?.name }} · {{ row.database || 'Default database' }}</small>
            <button type="button" class="kd-btn sm" @click="openQueryTab(row.sql, row.connectionId, row.database)"><Icon name="export" />Open in new tab</button>
            <button type="button" class="kd-btn quiet sm" @click="copyText(row.sql)"><Icon name="copy" />Copy SQL</button>
          </div>
        </div>
        <button v-if="visible.length < matches.length" type="button" class="kd-btn sm dq-more" @click="visibleCount += 100">Show more</button>
      </div>
      <footer class="dq-side-footer">
        <form v-if="editRetention" @submit.prevent="saveLimit">
          <label for="dq-retention">Queries per connection</label>
          <input id="dq-retention" v-model.number="retention" class="kd-input" type="number" min="0" max="5000" required>
          <button class="kd-btn sm" type="submit" :disabled="saving">Save</button>
        </form>
        <template v-else>
          <span>{{ queryPreferences.retention ? `Keeps the last ${queryPreferences.retention} queries` : 'History is off' }}</span><span class="kd-sp"></span>
          <button class="kd-btn quiet sm" type="button" @click="editRetention = true">Change</button>
        </template>
      </footer>
    </template>
    <div v-else class="dq-side-list">
      <p v-if="!queryPreferences.snippets.length && !loading" class="dq-side-note">No snippets. Add a prefix to insert SQL with Tab.</p>
      <div v-for="(snippet, index) in queryPreferences.snippets" :key="snippet.prefix" class="dq-snippet" :class="{ on: draft && editing === index, off: !snippet.enabled }">
        <button type="button" :title="`Edit ${snippet.prefix}`" @click="edit(index)"><code>{{ snippet.prefix }}</code><span>{{ snippet.name || snippet.body.split('\n')[0] }}</span></button>
        <button type="button" role="switch" class="kd-tog" :aria-checked="snippet.enabled" :aria-label="`Show ${snippet.prefix} in completion`" :disabled="saving" @click="toggle(index)"></button>
      </div>
      <form v-if="draft" class="dq-side-fields" @submit.prevent="saveSnippet">
        <div class="kd-f"><label for="dq-prefix">Prefix</label>
          <input id="dq-prefix" v-model="draft.prefix" class="kd-input mono" pattern="[a-zA-Z0-9_\-]+" maxlength="64" required></div>
        <div class="kd-f"><label for="dq-snippet-name">Name</label>
          <input id="dq-snippet-name" v-model="draft.name" class="kd-input" maxlength="120" placeholder="Select with limit"></div>
        <div class="kd-f"><label for="dq-snippet-body">Body</label>
          <textarea id="dq-snippet-body" v-model="draft.body" class="kd-input mono" rows="6" spellcheck="false" required></textarea></div>
        <span class="kd-help">Tab jumps between fields such as <code>${1:table}</code>. Disabled snippets stay saved but do not show in completion.</span>
        <div class="kd-row">
          <button v-if="editing !== null" class="kd-ib" type="button" aria-label="Delete snippet" title="Delete snippet" @click="removeSnippet"><Icon name="trash" /></button><span class="kd-sp"></span>
          <button class="kd-btn quiet sm" type="button" @click="draft = null">Cancel</button>
          <button class="kd-btn pri sm" type="submit" :disabled="saving">Save snippet</button>
        </div>
      </form>
    </div>
  </aside>
</template>
