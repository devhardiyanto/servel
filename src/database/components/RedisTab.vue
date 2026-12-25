<script setup lang="ts">
// Redis browser (KD-R1): pohon key di kiri, nilai key dan command runner di kanan.
import { computed, ref, watch } from 'vue'
import { asDbError, dbRedisAdd, dbRedisDelete, dbRedisExpiry, dbRedisField, dbRedisFlush, dbRedisRename, dbRedisScan, dbRedisValue, dbTree,
  type RedisKey, type RedisKeyValue } from '../api'
import { errorMessage } from '../databaseTools'
import { groupRedisKeys, redisKinds } from '../redisKeys'
import { connect, connById, confirm, live, openRedisDatabase, refreshConnection, tabCommands, toast, withWriteLock, type Tab } from '../store'
import Icon from './Icon.vue'
import RedisDialog from './RedisDialog.vue'
import RedisKeyTree from './RedisKeyTree.vue'
import RedisRunner from './RedisRunner.vue'
import RedisValue from './RedisValue.vue'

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
const consoleBusy = ref(false)
const dialog = ref<'key' | 'field' | 'rename' | null>(null)
const dialogError = ref('')
const databases = ref<{ name: string; keys: number }[]>([])
const total = computed(() => databases.value.find((item) => item.name === `db${database.value}`)?.keys ?? null)
const embedded = base.startsWith('project-tab:')
const branch = computed(() => groupRedisKeys([...keys.value.values()].filter((key) => !kind.value || key.kind === kind.value)))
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
async function loadDatabases(): Promise<void> {
  try { databases.value = (await dbTree(base, [])).map((node) => ({ name: node.name, keys: Number(node.detail ?? 0) })) }
  catch { databases.value = [] }
}
async function scan(reset = false): Promise<void> {
  if (status.value.status !== 'connected' || (!reset && (loading.value || cursor.value === '0'))) return
  if (reset) {
    clear()
    appliedPattern.value = pattern.value.trim()
    void loadDatabases()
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
  const label = `${tokens.length} key${tokens.length === 1 ? '' : 's'}`
  if (!tokens.length || !await confirm({ title: `Delete ${label} from db${database.value}?`,
    body: `${names.join('\n')}\n\nRuns UNLINK. This cannot be undone.`, action: `Delete ${label}`, danger: true })) return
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
    void loadDatabases()
    toast(`Deleted ${count} Redis key${count === 1 ? '' : 's'}.`)
  } catch (error) { scanError.value = errorMessage(asDbError(error)) }
  finally { writeBusy.value = false }
}
async function submit(value: { name: string; kind: string; field: string; value: string }): Promise<void> {
  const mode = dialog.value
  const key = active.value
  if (!mode || writeBusy.value || (mode !== 'key' && !key)) return
  writeBusy.value = true
  dialogError.value = ''
  try {
    const token = await withWriteLock(base, () => mode === 'key' ? dbRedisAdd(id, value)
      : mode === 'rename' ? dbRedisRename(id, key!.token, value.name)
        : dbRedisField(id, key!.token, value.field, value.value).then(() => key!.token))
    if (token === null) return
    if (mode === 'rename') {
      keys.value.delete(key!.token)
      selected.value = selected.value.filter((item) => item !== key!.token)
    }
    const next = mode === 'field' ? key! : { token, name: value.name, kind: mode === 'key' ? value.kind : key!.kind }
    keys.value.set(token, next)
    dialog.value = null
    if (mode === 'key') void loadDatabases()
    await inspect(next)
  } catch (error) { dialogError.value = errorMessage(asDbError(error)) }
  finally { writeBusy.value = false }
}
async function flush(): Promise<void> {
  const name = `db${database.value}`
  const count = total.value === null ? 'Every key' : `All ${total.value.toLocaleString('en-US')} keys`
  if (writeBusy.value || !await confirm({ title: `Flush ${name}?`, danger: true, action: `Flush ${name}`, typeText: name,
    body: `${count} in ${name} of ${conn.value?.name} are deleted. Other databases on this server stay as they are. This cannot be undone.` })) return
  writeBusy.value = true
  try {
    if (await withWriteLock(base, () => dbRedisFlush(id, Number(database.value)).then(() => true)) === null) return
    toast(`Flushed ${name}.`)
    if (!embedded) void refreshConnection(base)
    void scan(true)
  } catch (error) { scanError.value = errorMessage(asDbError(error)) }
  finally { writeBusy.value = false }
}
tabCommands.set(props.tab.id, { running: () => writeBusy.value || consoleBusy.value, refresh: () => { void scan(true) },
  flushDatabase: () => { if (status.value.status === 'connected') void flush() } })
</script>

<template>
  <section class="nr-work">
    <div v-if="conn?.production" class="dq-notice">Production connection. Writes require an unlock.</div>
    <div v-if="status.status !== 'connected'" class="nr-empty">
      <p v-if="status.status === 'connecting'" role="status">Connecting to Redis…</p>
      <template v-else>
        <p v-if="status.error" role="alert">{{ status.error.message }}</p>
        <p v-else>Connect to browse Redis keys.</p>
        <button type="button" class="kd-btn sm pri" @click="connect(base)">Connect</button>
      </template>
    </div>
    <div v-else class="nr-split">
      <aside class="nr-keys" aria-label="Redis keys">
        <header><b>Keys</b><span class="kd-sp"></span>
          <button type="button" class="kd-ib" aria-label="Add key" title="Add key" :disabled="writeBusy" @click="dialogError = ''; dialog = 'key'"><Icon name="plus" /></button>
          <button type="button" class="kd-ib" aria-label="Rescan" title="Rescan (F5)" :disabled="loading || writeBusy" @click="scan(true)"><Icon name="refresh" /></button></header>
        <div class="nr-pick">
          <select class="kd-input" aria-label="Redis database" :value="`db${database}`" :disabled="embedded || !databases.length" @change="openRedisDatabase(base, ($event.target as HTMLSelectElement).value.slice(2)); ($event.target as HTMLSelectElement).value = `db${database}`">
            <option v-if="!databases.length" :value="`db${database}`">db{{ database }}</option>
            <option v-for="item in databases" :key="item.name" :value="item.name">{{ item.name }} · {{ item.keys.toLocaleString('en-US') }} keys</option>
          </select>
          <select v-model="kind" class="kd-input" aria-label="Key type">
            <option value="">All types</option>
            <option v-for="type in redisKinds" :key="type">{{ type }}</option>
          </select>
        </div>
        <form class="nr-find" @submit.prevent>
          <Icon name="search" /><input v-model="pattern" type="search" placeholder="Pattern, e.g. user:*" aria-label="Key pattern" title="Press Enter to scan" @change="scan(true)" />
        </form>
        <p class="kd-help">Uses SCAN with MATCH, 500 keys per step. Never KEYS, so the server is not blocked.</p>
        <p v-if="scanError" class="dq-notice" role="alert">{{ scanError }}</p>
        <div class="nr-tree">
          <p v-if="!loading && !branch.count" class="kd-help">No keys match this view.</p>
          <RedisKeyTree :branch="branch" :active="active?.token ?? null" :selected="selected" :disabled="writeBusy" @inspect="inspect" @toggle="toggle" />
        </div>
        <footer>
          <span role="status">{{ loading ? 'Scanning keys…' : `Scanned ${keys.size.toLocaleString('en-US')}${total === null || appliedPattern ? '' : ` of ${total.toLocaleString('en-US')}`} keys` }}</span><span class="kd-sp"></span>
          <button v-if="cursor !== '0'" type="button" class="kd-btn sm" :disabled="loading || writeBusy" @click="scan()">Load more</button>
        </footer>
        <footer v-if="selected.length" class="sel">
          <b>{{ selected.length }} selected</b><span class="kd-sp"></span>
          <button type="button" class="kd-btn sm quiet" :disabled="writeBusy" @click="selected = []">Clear</button>
          <button type="button" class="kd-btn sm danger" :disabled="writeBusy" @click="remove"><Icon name="trash" />Delete</button>
        </footer>
      </aside>
      <article class="nr-detail">
        <RedisValue v-if="active && detail" :item="active" :detail="detail" :busy="writeBusy" @refresh="inspect(active)" @expiry="setExpiry"
          @rename="dialogError = ''; dialog = 'rename'" @field="dialogError = ''; dialog = 'field'" />
        <div v-else class="nr-none">
          <p v-if="inspecting" role="status" class="kd-help">Loading value…</p>
          <p v-else-if="!active" class="kd-help">Select a key to see its value.</p>
          <button v-else type="button" class="kd-btn sm" @click="inspect(active)">Retry</button>
        </div>
        <p v-if="detailError" class="dq-notice" role="alert">{{ detailError }}</p>
        <RedisRunner :id="id" v-model:busy="consoleBusy" :base="base" :label="`${conn?.name} · db${database}`" />
      </article>
    </div>
    <RedisDialog v-if="dialog" :mode="dialog" :name="active?.name ?? ''" :database="String(database)" :busy="writeBusy" :error="dialogError" @close="dialog = null" @submit="submit" />
  </section>
</template>
