<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { asDbError, dbDatabaseTables, dbQueryCancel, type DatabaseTarget, type TableRef } from '../api'
import { dbFindData, type FindGroup, type FindRequest } from '../searchApi'
import { confirm, connById, openFoundRows, tabCommands, type Tab } from '../store'
import { gridSearchTerm, matchParts } from '../tableSearch'
import DatabasePicker from './DatabasePicker.vue'

const props = defineProps<{ tab: Tab }>()
const mongo = connById(props.tab.connId)?.kind === 'mongodb'
const target = ref<DatabaseTarget | null>(props.tab.connId && !mongo
  ? { connectionId: props.tab.connId, database: props.tab.path?.[0] ?? '' } : null)
const inputField = ref<HTMLInputElement>()
const picker = ref<HTMLDetailsElement>()
onMounted(() => inputField.value?.focus())
const text = ref('')
const mode = ref<FindRequest['mode']>('contains')
const views = ref(false)
const limit = ref(50)
const tables = ref<TableRef[]>([])
const selected = ref<TableRef[]>([])
const loading = ref(false)
const error = ref('')
const running = ref('')
const stopped = ref(false)
const request = ref<FindRequest>()
const groups = ref<FindGroup[]>([])
const hits = computed(() => groups.value.filter(g => g.rows.length))
const ordered = computed(() => [...hits.value, ...groups.value.filter(g => !g.rows.length)])
const rows = computed(() => hits.value.reduce((n, g) => n + g.rows.length, 0))
const identity = (t: TableRef) => JSON.stringify([t.schema, t.name])
const name = (t: TableRef) => [t.schema, t.name].filter(Boolean).join('.')
let sequence = 0

async function load() {
  const token = ++sequence
  request.value = undefined
  groups.value = []
  tables.value = selected.value = []
  error.value = ''
  loading.value = !!target.value?.database
  if (!target.value?.database) return
  try {
    const items = await dbDatabaseTables(target.value, views.value)
    if (token === sequence) {
      tables.value = items
      selected.value = [...items]
    }
  } catch (e) {
    if (token === sequence) error.value = asDbError(e).message
  } finally {
    if (token === sequence) loading.value = false
  }
}
watch([target, views], load, { immediate: true })

async function run() {
  if (!target.value || !text.value.trim() || !selected.value.length || running.value) return
  if (picker.value) picker.value.open = false
  const input: FindRequest = {
    target: target.value, text: text.value, mode: mode.value, tables: [...selected.value],
    limit: limit.value, confirmed: false,
  }
  const token = ++sequence
  if (connById(input.target.connectionId)?.production) {
    input.confirmed = await confirm({
      title: 'Find data', body: 'This scans up to ' + input.tables.length + (input.tables.length === 1 ? ' table' : ' tables') + ' on a production server.',
      action: 'Scan tables',
    })
    if (!input.confirmed || sequence !== token) return
  }
  const key = crypto.randomUUID()
  running.value = key
  request.value = input
  props.tab.title = 'Find: ' + input.text
  props.tab.connId = input.target.connectionId
  props.tab.path = [input.target.database]
  groups.value = []
  error.value = ''
  stopped.value = false
  try {
    await dbFindData(key, input, group => {
      if (token === sequence) groups.value.push(group)
    })
  } catch (e) {
    if (!stopped.value) error.value = asDbError(e).message
  } finally { running.value = '' }
}

async function stop() {
  if (!running.value || stopped.value) return
  stopped.value = true
  try { await dbQueryCancel(running.value) }
  catch (e) { stopped.value = false; error.value = asDbError(e).message }
}
function dispose() { sequence++; void stop() }
tabCommands.set(props.tab.id, { dispose })
onBeforeUnmount(() => { dispose(); tabCommands.delete(props.tab.id) })

function open(group: FindGroup, row?: FindGroup['rows'][number]) {
  if (!request.value) return
  const filters = row?.key.map(({ column, value }) => ({ column, value, op: 'eq' as const })) ?? []
  openFoundRows(request.value.target.connectionId, group.table, filters.length ? '' : gridSearchTerm(request.value.text), filters)
}
</script>

<template>
  <section class="find" aria-label="Find data">
    <p v-if="mongo" class="kd-help">MongoDB: Coming in a later version</p>
    <template v-else>
      <form @submit.prevent="run">
        <input ref="inputField" v-model="text" class="kd-input" type="search" aria-label="Find data" placeholder="Find data" maxlength="500" :disabled="!!running">
        <DatabasePicker v-model="target" label="Search in" :disabled="!!running" />
        <details v-if="tables.length" ref="picker" class="tables" @keydown.esc="($event.currentTarget as HTMLDetailsElement).open = false">
          <summary class="kd-btn sm">Tables: {{ selected.length === tables.length ? 'all ' : '' }}{{ selected.length }}</summary>
          <fieldset :disabled="!!running">
            <label><input type="checkbox" :checked="selected.length === tables.length" :indeterminate="!!selected.length && selected.length < tables.length"
              @change="selected = selected.length === tables.length ? [] : [...tables]"> All tables</label>
            <label v-for="table in tables" :key="identity(table)"><input v-model="selected" type="checkbox" :value="table"> {{ name(table) }}</label>
          </fieldset>
        </details>
        <select v-model="mode" class="kd-input" aria-label="Match" :disabled="!!running">
          <option value="contains">Contains</option><option value="exact">Exact</option><option value="starts">Starts with</option>
        </select>
        <label><input v-model.number="limit" class="kd-input limit" type="number" min="1" max="500" required :disabled="!!running"> rows per table</label>
        <label><input v-model="views" type="checkbox" :disabled="!!running"> Views</label>
        <button v-if="running" type="button" class="kd-btn sm" :disabled="stopped" @click="stop">{{ stopped ? 'Stopping…' : 'Stop' }}</button>
        <button v-else class="kd-btn sm pri" :disabled="loading || !text.trim() || !selected.length">Find</button>
      </form>
      <div v-if="error" role="alert" class="dq-notice">{{ error }} <button v-if="!tables.length" class="kd-btn sm" @click="load">Retry</button></div>
      <div v-if="request" role="status" class="line">
        <progress :max="request.tables.length" :value="groups.length" aria-label="Tables checked" />
        {{ stopped ? 'Stopped · ' : '' }}{{ groups.length }} of {{ request.tables.length }} {{ request.tables.length === 1 ? 'table' : 'tables' }} · {{ hits.length }} with matches · {{ rows }} {{ rows === 1 ? 'row' : 'rows' }}
      </div>
      <p v-else role="status">{{ loading ? 'Loading tables…' : !target ? 'Choose a database.' : !tables.length ? 'No accessible tables.' : 'Enter a value and press Enter to search.' }}</p>
      <p class="kd-help">Numbers match exactly when the search is a number. Binary and geometry columns are skipped. Runs read-only with a 5 s timeout per table.</p>
      <section v-for="g in ordered" :key="identity(g.table)" :class="{ muted: !g.rows.length }">
        <header class="line">
          <strong>{{ name(g.table) }}</strong>
          <span>{{ g.timedOut ? 'timed out' : g.error || (g.rows.length ? g.rows.length + (g.more ? '+' : '') + (g.rows.length === 1 && !g.more ? ' row' : ' rows') : 'no matches') }}</span>
          <button v-if="g.rows.length" class="kd-btn quiet sm" @click="open(g)">Open all in {{ g.table.name }}</button>
        </header>
        <div v-for="(row, i) in g.rows" :key="i" class="hit">
          <div><div v-for="match in row.matches" :key="match.column">
            <code>{{ match.column }}</code>
            <template v-for="(part, n) in matchParts(match.value, request?.text ?? '')" :key="n"><mark v-if="n % 2">{{ part }}</mark><template v-else>{{ part }}</template></template>
          </div></div>
          <span class="muted">{{ row.context.map(f => f.column + ' ' + f.value).join(' · ') }}</span>
          <button class="kd-btn sm" @click="open(g, row)">{{ row.key.length ? 'Open row' : 'Open table' }}</button>
        </div>
      </section>
    </template>
  </section>
</template>

<style scoped>
.find { flex: 1; min-height: 0; overflow: auto; padding: var(--space-3); }
form, .line, label, .hit { display: flex; align-items: center; gap: var(--space-2); }
form, .line { flex-wrap: wrap; padding-block: var(--space-2); }
form .kd-input { width: auto; }
form .limit { width: 5em; }
form .kd-input[type=search] { flex: 1 1 165px; min-width: 130px; width: 165px; }
form :deep(.bd-picker) { flex: 2 1 235px; min-width: 0; padding: 0; border: 0; }
form :deep(.bd-picker legend) { position: absolute; clip-path: inset(50%); }
form :deep(.bd-picker select) { min-width: 0; text-overflow: ellipsis; }
.tables { position: relative; }
.tables fieldset { position: absolute; right: 0; z-index: 2; max-height: 36vh; overflow: auto; min-width: 200px; background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--radius-sm); box-shadow: var(--shadow-md); }
label { white-space: nowrap; padding-block: var(--space-1); }
progress { accent-color: var(--accent); }
header { background: var(--surface); padding-inline: var(--space-2); }
.line button { margin-left: auto; }
.hit { padding: var(--space-2); border-bottom: 1px solid var(--border); overflow-wrap: anywhere; }
.hit > :is(div, span) { flex: 1; min-width: 0; }
code { color: var(--accent); margin-right: var(--space-2); }
mark { background: var(--amber); color: var(--bg); }
.muted { color: var(--muted); }
</style>
