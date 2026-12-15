<script setup lang="ts">
import JsonView from './JsonView.vue'
import { computed, ref, watch } from 'vue'
import { asDbError, dbRedisConsole, dbRedisDelete, dbRedisExpiry, dbRedisScan, dbRedisValue,
  type RedisKey, type RedisKeyValue } from '../api'
import { errorMessage } from '../databaseTools'
import { groupRedisKeys } from '../redisKeys'
import { connect, connById, confirm, live, tabCommands, toast, withWriteLock, type Tab } from '../store'
import RedisKeyTree from './RedisKeyTree.vue'

const props = defineProps<{ tab: Tab }>()
// Koneksi asal (status, kunci production) dan id perintah: database bernomor
// dari pohon memakai sesi turunan `<id>#db<N>` di backend.
const base = props.tab.connId!
const id = props.tab.redisDb != null ? `${base}#db${props.tab.redisDb}` : base
const conn = computed(() => connById(base))
const status = computed(() => live(base))
const database = computed(() => props.tab.redisDb ?? (conn.value?.database.trim() || '0'))
const pattern = ref('')
const appliedPattern = ref('')
const kind = ref('')
const types = ['string', 'hash', 'list', 'set', 'zset', 'stream']
const keys = ref(new Map<string, RedisKey>())
const cursor = ref('0')
const selected = ref<string[]>([])
const loading = ref(false)
const scanError = ref('')
const active = ref<RedisKey | null>(null)
const detail = ref<RedisKeyValue | null>(null)
const detailError = ref('')
const inspecting = ref(false)
const writeBusy = ref(false)
const seconds = ref<number | string>('')
const view = ref<'keys' | 'console'>('keys')
const format = ref<'table' | 'json'>('table')
const command = ref('')
const consoleBusy = ref(false)
const history = ref<{ command: string; result: string; failed: boolean }[]>([])
const branch = computed(() => groupRedisKeys([...keys.value.values()].filter((key) => !kind.value || key.kind === kind.value)))
const validTtl = computed(() => typeof seconds.value === 'number' && Number.isInteger(seconds.value)
  && seconds.value >= 1 && seconds.value <= 4_294_967_295)
let scanSequence = 0
let valueSequence = 0

function clear(): void {
  scanSequence++
  valueSequence++
  keys.value = new Map()
  selected.value = []
  cursor.value = '0'
  active.value = null
  detail.value = null
  loading.value = false
  inspecting.value = false
  scanError.value = ''
  detailError.value = ''
}
async function scan(reset = false): Promise<void> {
  if (status.value.status !== 'connected' || (!reset && (loading.value || cursor.value === '0'))) return
  if (reset) {
    clear()
    appliedPattern.value = pattern.value.trim()
  }
  const sequence = ++scanSequence
  scanError.value = ''
  loading.value = true
  try {
    const result = await dbRedisScan(id, cursor.value, appliedPattern.value)
    if (sequence !== scanSequence) return
    for (const key of result.keys) keys.value.set(key.token, key)
    cursor.value = result.cursor
  } catch (error) {
    if (sequence === scanSequence) scanError.value = errorMessage(asDbError(error))
  } finally { if (sequence === scanSequence) loading.value = false }
}
watch(() => status.value.status, (state) => {
  if (state === 'connected') void scan(true)
  else clear()
}, { immediate: true })

async function inspect(key: RedisKey): Promise<void> {
  const sequence = ++valueSequence
  active.value = key
  detail.value = null
  detailError.value = ''
  inspecting.value = true
  try {
    const value = await dbRedisValue(id, key.token)
    if (sequence !== valueSequence) return
    detail.value = value
    seconds.value = value.ttl ?? ''
  } catch (error) {
    if (sequence === valueSequence) detailError.value = errorMessage(asDbError(error))
  } finally { if (sequence === valueSequence) inspecting.value = false }
}
async function setExpiry(value: number | null): Promise<void> {
  const key = active.value
  if (!key || writeBusy.value) return
  writeBusy.value = true
  try {
    if (await withWriteLock(base, () => dbRedisExpiry(id, key.token, value).then(() => true)) === null) return
    if (active.value?.token === key.token) await inspect(key)
    toast(value === null ? 'Expiry removed.' : 'TTL updated.')
  } catch (error) { detailError.value = errorMessage(asDbError(error)) }
  finally { writeBusy.value = false }
}
function toggle(token: string): void {
  const index = selected.value.indexOf(token)
  if (index >= 0) selected.value.splice(index, 1)
  else if (selected.value.length < 500) selected.value.push(token)
  else toast('Select up to 500 keys at a time.')
}
async function remove(): Promise<void> {
  const tokens = [...selected.value]
  const names = tokens.map((token) => keys.value.get(token)?.name || '(empty key)')
  if (!tokens.length || !await confirm({ title: `Delete ${tokens.length} keys from db${database.value}?`,
    body: names.join('\n'), action: 'Delete keys', danger: true })) return
  writeBusy.value = true
  try {
    const count = await withWriteLock(base, () => dbRedisDelete(id, tokens))
    if (count === null) return
    if (active.value && tokens.includes(active.value.token)) {
      ++valueSequence
      inspecting.value = false
      detail.value = null
      active.value = null
    }
    for (const key of tokens) keys.value.delete(key)
    selected.value = []
    toast(`Deleted ${count} Redis keys.`)
  } catch (error) { scanError.value = errorMessage(asDbError(error)) }
  finally { writeBusy.value = false }
}
async function runConsole(): Promise<void> {
  const input = command.value.trim()
  if (!input || consoleBusy.value) return
  consoleBusy.value = true
  try {
    const result = await withWriteLock(base, () => dbRedisConsole(id, input).then((data) => ({ data })))
    if (result === null) return
    history.value.push({ command: input, result: JSON.stringify(result.data, null, 2), failed: false })
    command.value = ''
  } catch (error) {
    history.value.push({ command: input, result: errorMessage(asDbError(error)), failed: true })
  } finally {
    if (history.value.length > 50) history.value.shift()
    consoleBusy.value = false
  }
}

const isPair = computed(() => !!detail.value && ['hash', 'zset', 'stream'].includes(detail.value.kind))
const rows = computed(() => Array.isArray(detail.value?.data) ? detail.value.data as unknown[] : [])
const pairLabels = computed(() => detail.value?.kind === 'zset' ? ['Member', 'Score']
  : detail.value?.kind === 'stream' ? ['Entry ID', 'Fields'] : ['Field', 'Value'])
const print = (value: unknown) => typeof value === 'string' ? value : JSON.stringify(value, null, 2)
tabCommands.set(props.tab.id, { running: () => writeBusy.value || consoleBusy.value, refresh: () => { void scan(true) } })
</script>

<template>
  <section class="nr-work">
    <header class="dq-toolbar">
      <strong>Redis</strong><span class="kd-tag">db{{ database }}</span>
      <div class="kd-seg" aria-label="Redis view">
        <button type="button" :aria-pressed="view === 'keys'" title="Find keys with SCAN, open a value, change its TTL or delete selected keys" @click="view = 'keys'">Browse keys</button>
        <button type="button" :aria-pressed="view === 'console'" title="Type one Redis command and see the reply, like redis-cli" @click="view = 'console'">Command console</button>
      </div>
    </header>
    <div v-if="conn?.production" class="dq-notice">Production connection. Writes require an unlock.</div>
    <div v-if="status.status !== 'connected'" class="nr-empty">
      <p v-if="status.status === 'connecting'" role="status">Connecting to Redis…</p>
      <template v-else>
        <p v-if="status.error" role="alert">{{ status.error.message }}</p>
        <p v-else>Connect to browse Redis keys.</p>
        <button type="button" class="kd-btn sm pri" @click="connect(base)">Connect</button>
      </template>
    </div>
    <div v-else-if="view === 'keys'" class="nr-split">
      <aside class="nr-keys" aria-label="Redis keys">
        <form class="nr-fields" @submit.prevent="scan(true)">
          <input v-model="pattern" class="kd-input" placeholder="user:*" aria-label="Key pattern" />
          <button type="submit" class="kd-btn sm" :disabled="loading || writeBusy">Scan</button>
        </form>
        <label class="nr-filter">Key type
          <select v-model="kind" class="kd-input">
            <option value="">All types</option>
            <option v-for="type in types" :key="type">{{ type }}</option>
          </select>
        </label>
        <p v-if="scanError" class="dq-notice" role="alert">{{ scanError }}</p>
        <p v-if="loading" role="status">Scanning keys…</p>
        <p v-else-if="!branch.count">No keys match this view.</p>
        <RedisKeyTree :branch="branch" :active="active?.token ?? null" :selected="selected" :disabled="writeBusy"
          @inspect="inspect" @toggle="toggle" />
        <div class="nr-fields">
          <span role="status">{{ keys.size }} keys scanned</span>
          <button v-if="cursor !== '0'" type="button" class="kd-btn sm" :disabled="loading || writeBusy" @click="scan()">Load next batch</button>
        </div>
        <div v-if="selected.length" class="nr-fields">
          <span>{{ selected.length }} selected</span>
          <button type="button" class="kd-btn sm quiet" :disabled="writeBusy" @click="selected = []">Clear</button>
          <button type="button" class="kd-btn sm danger" :disabled="writeBusy" @click="remove">Delete</button>
        </div>
      </aside>
      <article class="nr-detail">
        <h2>{{ active?.name || (active ? '(empty key)' : 'Key details') }}</h2>
        <p v-if="!active">Select a key to view its value.</p>
        <p v-if="inspecting" role="status">Loading value…</p>
        <p v-if="detailError" class="dq-notice" role="alert">{{ detailError }}</p>
        <button v-if="active && !detail && !inspecting" type="button" class="kd-btn sm" @click="inspect(active)">Retry</button>
        <template v-if="detail && active">
          <div class="nr-fields">
            <span class="kd-tag">{{ detail.kind }}</span>
            <span>{{ detail.length }} {{ detail.kind === 'string' ? 'bytes' : 'items' }}</span>
            <span>{{ detail.ttl === null ? 'No expiry' : `TTL: ${detail.ttl} s` }}</span>
            <button class="kd-btn sm" type="button" :disabled="writeBusy" @click="inspect(active)">Refresh</button>
          </div>
          <form class="nr-fields" @submit.prevent="validTtl && setExpiry(Number(seconds))">
            <label>TTL (seconds) <input v-model.number="seconds" class="kd-input nr-number" type="number" min="1" max="4294967295" /></label>
            <button type="submit" class="kd-btn sm" :disabled="writeBusy || !validTtl">Set</button>
            <button type="button" class="kd-btn sm" :disabled="writeBusy || detail.ttl === null" @click="setExpiry(null)">Persist</button>
          </form>
          <p v-if="detail.partial" class="kd-help">Showing a sample of the value.</p>
          <div v-if="detail.kind !== 'string'" class="nr-fields">
            <button type="button" class="kd-btn sm" :aria-pressed="format === 'table'" @click="format = 'table'">Table</button>
            <button type="button" class="kd-btn sm" :aria-pressed="format === 'json'" @click="format = 'json'">JSON</button>
          </div>
          <JsonView v-if="detail.kind === 'string' || format === 'json'" class="nr-code" :text="print(detail.data)" />
          <table v-else class="bd-grid">
            <thead><tr><th>{{ isPair ? pairLabels[0] : '#' }}</th><th>{{ isPair ? pairLabels[1] : 'Value' }}</th></tr></thead>
            <tbody><tr v-for="(row, i) in rows" :key="i">
              <td>{{ isPair && Array.isArray(row) ? print(row[0]) : i + 1 }}</td>
              <td><code>{{ isPair && Array.isArray(row) ? print(row[1]) : print(row) }}</code></td>
            </tr></tbody>
          </table>
        </template>
      </article>
    </div>
    <div v-else class="nr-console">
      <div class="dq-toolbar"><strong>Command console</strong><span class="kd-help">db{{ database }}</span><span class="kd-sp"></span>
        <button class="kd-btn sm quiet" type="button" :disabled="!history.length" @click="history = []">Clear output</button>
      </div>
      <div v-if="!history.length" class="nr-console-help">
        <p>Type one Redis command and press Enter to see the reply, for example <code>SCAN 0 COUNT 100</code> or <code>HGETALL user:18:profile</code>.</p>
        <p>Read commands run directly. Writes such as SET or EXPIRE follow the production lock. KEYS, DEL, FLUSHDB and server commands are refused; use Browse keys to find and delete keys.</p>
      </div>
      <div v-else class="nr-output" aria-live="polite">
        <div v-for="(entry, index) in history" :key="index">
          <strong class="kd-mono">&gt; {{ entry.command }}</strong>
          <pre class="nr-code" :class="{ 'dq-notice': entry.failed }">{{ entry.result }}</pre>
        </div>
      </div>
      <form class="nr-fields" @submit.prevent="runConsole">
        <input v-model="command" class="kd-input" aria-label="Redis command" placeholder="HGET user:18:profile plan" autocomplete="off" />
        <button type="submit" class="kd-btn sm pri" :disabled="consoleBusy || !command.trim()">{{ consoleBusy ? 'Running…' : 'Run' }}</button>
      </form>
    </div>
  </section>
</template>
