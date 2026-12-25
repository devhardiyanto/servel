<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { asDbError, dbDatabaseTables, dbQueryCancel, type DatabaseTarget, type TableRef } from '../api'
import { dbFindData, type FindGroup, type FindRequest } from '../searchApi'
import { confirm, connById, openFoundRows, tabCommands, type Tab } from '../store'
import { gridSearchTerm, matchParts } from '../tableSearch'
import DatabasePicker from './DatabasePicker.vue'
import Icon from './Icon.vue'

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
const next = computed(() => running.value && !stopped.value ? request.value?.tables[groups.value.length] : undefined)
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
        <label class="term"><Icon name="search" /><input ref="inputField" v-model="text" type="search" aria-label="Find data" placeholder="Find data" maxlength="500" :readonly="!!running"></label>
        <DatabasePicker v-model="target" label="Search in" :disabled="!!running" />
        <details v-if="tables.length" ref="picker" class="tables" @keydown.esc="($event.currentTarget as HTMLDetailsElement).open = false">
          <summary class="pick">Tables: {{ selected.length === tables.length ? 'all ' : '' }}{{ selected.length }}<Icon name="down" :size="12" /></summary>
          <fieldset :disabled="!!running">
            <label><input type="checkbox" :checked="selected.length === tables.length" :indeterminate="!!selected.length && selected.length < tables.length"
              @change="selected = selected.length === tables.length ? [] : [...tables]"> All tables</label>
            <label v-for="table in tables" :key="identity(table)"><input v-model="selected" type="checkbox" :value="table"> {{ name(table) }}</label>
          </fieldset>
        </details>
        <span class="bd-pick"><select v-model="mode" aria-label="Match" :disabled="!!running">
          <option value="contains">Contains</option><option value="exact">Exact</option><option value="starts">Starts with</option>
        </select></span>
        <label><input v-model.number="limit" class="kd-input limit" type="number" min="1" max="500" required :disabled="!!running"> rows per table</label>
        <button id="find-views" type="button" role="switch" class="kd-tog" :aria-checked="views" :disabled="!!running" @click="views = !views"></button><label for="find-views">Views</label>
        <span class="kd-sp"></span>
        <button v-if="running" type="button" class="kd-btn sm" :disabled="stopped" @click="stop"><Icon name="stop" />{{ stopped ? 'Stopping…' : 'Stop' }}</button>
        <button v-else class="kd-btn sm pri" :disabled="loading || !text.trim() || !selected.length">Find</button>
      </form>
      <div v-if="error" role="alert" class="dq-notice">{{ error }} <button v-if="!tables.length" class="kd-btn sm" @click="load">Retry</button></div>
      <div v-if="request" role="status" class="line">
        <progress :max="request.tables.length" :value="groups.length" aria-label="Tables checked" />
        {{ stopped ? 'Stopped · ' : '' }}{{ groups.length }} of {{ request.tables.length }} {{ request.tables.length === 1 ? 'table' : 'tables' }} · {{ hits.length }} with matches · {{ rows }} {{ rows === 1 ? 'row' : 'rows' }}<template v-if="next"> · checking <b>{{ name(next) }}</b></template>
      </div>
      <p v-else role="status">{{ loading ? 'Loading tables…' : !target ? 'Choose a database.' : !tables.length ? 'No accessible tables.' : 'Enter a value and press Enter to search.' }}</p>
      <p class="info"><Icon name="warn" />Text columns are searched as chosen above. Numbers match only when the search is a number. Binary and geometry columns are skipped. Runs read-only; each table stops after 5 s.</p>
      <section v-for="g in ordered" :key="identity(g.table)"  class="group" :class="{ muted: !g.rows.length }">
        <header>
          <Icon name="table" /><strong>{{ name(g.table) }}</strong>
          <span>{{ g.timedOut ? 'timed out' : g.error || (g.rows.length ? g.rows.length + (g.more ? '+' : '') + (g.rows.length === 1 && !g.more ? ' row' : ' rows') : 'no matches') }}</span>
          <button v-if="g.rows.length" class="kd-btn quiet sm" @click="open(g)">Open all in {{ g.table.name }}</button>
        </header>
        <div v-for="(row, i) in g.rows" :key="i" class="hit">
          <div class="found"><div v-for="match in row.matches" :key="match.column">
            <code>{{ match.column }}</code>
            <span class="value"><template v-for="(part, n) in matchParts(match.value, request?.text ?? '')" :key="n"><mark v-if="n % 2">{{ part }}</mark><template v-else>{{ part }}</template></template></span>
          </div></div>
          <span class="muted">{{ row.context.map(f => f.column + ' ' + f.value).join(' · ') }}</span>
          <button class="kd-btn quiet sm" @click="open(g, row)">{{ row.key.length ? 'Open row' : 'Open table' }}</button>
        </div>
      </section>
    </template>
  </section>
</template>

<style scoped>
.find { flex: 1; min-height: 0; overflow: auto; padding: 12px 16px; display: flex; flex-direction: column; gap: 10px; }
.find > p { margin: 0; }
.find > * { flex: none; }
form, .line, form label { display: flex; align-items: center; gap: 8px; }
form { flex-wrap: wrap; }
form label { white-space: nowrap; font-size: 13px; }
.term { flex: 0 1 300px; min-width: 160px; height: 28px; padding: 0 10px; border: 1px solid var(--border-strong); border-radius: var(--radius-xs); background: var(--bg); color: var(--muted); }
.term:focus-within { outline: 2px solid var(--accent); outline-offset: -1px; }
.term input { flex: 1; min-width: 0; height: 26px; border: 0; background: none; color: var(--text); font: 13px var(--font-sans); outline: none; }
.limit { width: 64px; height: 28px; }
form .kd-tog { margin: 0; }
.tables { position: relative; }
.pick { display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 8px; border: 1px solid var(--border-strong); border-radius: var(--radius-xs); background: var(--bg); font: 500 12.5px var(--font-sans); list-style: none; cursor: pointer; }
.pick:focus-visible { outline: 2px solid var(--accent); outline-offset: -1px; }
.tables fieldset { position: absolute; left: 0; z-index: 2; margin: 4px 0 0; padding: 8px 12px; max-height: 36vh; overflow: auto; min-width: 200px; background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--radius-sm); box-shadow: var(--shadow-md); }
.tables fieldset label { padding-block: 4px; }
.line { flex-wrap: wrap; font-size: 12px; color: var(--muted); }
.line b { color: var(--text); font-weight: 600; }
progress { width: 180px; height: 5px; appearance: none; border: 0; border-radius: 3px; overflow: hidden; background: var(--surface3); }
progress::-webkit-progress-bar { background: var(--surface3); }
progress::-webkit-progress-value { background: var(--accent); }
.info { display: flex; align-items: flex-start; gap: 10px; padding: 9px 12px; border: 1px solid var(--border); border-radius: var(--radius-sm); font-size: 12px; color: var(--muted); }
.info .kd-icon { flex: none; margin-top: 2px; }
.group { border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface); overflow: hidden; }
.group header { display: flex; align-items: center; gap: 8px; min-height: 36px; padding: 0 10px; font-size: 12.5px; }
.group header > span { color: var(--muted); }
.group button { margin-left: auto; flex: none; }
.group.muted { color: var(--muted); background: none; }
.group.muted header { min-height: 30px; }
.hit { display: flex; align-items: center; gap: 10px; min-height: 36px; padding: 5px 10px; border-top: 1px solid var(--border); font-size: 12px; overflow-wrap: anywhere; }
.found { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
.found > div { display: flex; align-items: baseline; gap: 10px; min-width: 0; }
.value { font-family: var(--font-mono); max-height: 4.5em; overflow: hidden; }
code { flex: none; padding: 1px 6px; border: 1px solid var(--border-strong); border-radius: var(--radius-xs); background: var(--surface2); font: 12px var(--font-mono); }
mark { padding: 0 1px; background: color-mix(in srgb, var(--amber) 38%, transparent); color: var(--text); }
.muted { color: var(--muted); }
</style>
