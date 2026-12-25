<script setup lang="ts">
// Ringkasan database atau schema (KD-O1): jumlah objek per grup dan daftar
// tabel dengan perkiraan baris. Database tanpa tabel memberi langkah
// berikutnya (KD-X2).
import { computed, onActivated, onMounted, ref, watch } from 'vue'
import ErrorState from './ErrorState.vue'
import { columnMatches } from '../columnFilter'
import { formatBytes, formatDetail } from '../treeFormat'
import Icon from './Icon.vue'
import { invoke } from '@tauri-apps/api/core'
import { asDbError, dbMigrationProjects, dbTableStats, type MigrationProject, type TableStat, type TreeNode } from '../api'
import { confirm, connById, db, loadChildren, nodeId, openDiagram, openObjectTab, openQueryTab, openTable, tableRefFrom, tabCommands, toast, withWriteLock } from '../store'

const props = defineProps<{ tabId: string; connId: string; path: string[]; title: string }>()
const conn = computed(() => connById(props.connId))
const st = computed(() => db.nodes[nodeId(props.connId, props.path)])
const children = computed(() => st.value?.items ?? [])
const groups = computed(() => children.value.filter((n) => n.kind === 'group'))
const schemas = computed(() => children.value.filter((n) => n.kind === 'schema' || n.kind === 'database'))
const direct = computed(() => children.value.filter((n) => n.kind === 'table' || n.kind === 'view'))

/** Grup tabel (`Tables`), dimuat untuk daftar di bawah. */
const tableGroup = computed(() => groups.value.find((g) => /^tables?$/i.test(g.name)) ?? null)
const tables = computed<TreeNode[]>(() => {
  if (direct.value.length) return direct.value
  const g = tableGroup.value
  return g ? db.nodes[nodeId(props.connId, g.path)]?.items ?? [] : []
})
const groupState = computed(() => tableGroup.value ? db.nodes[nodeId(props.connId, tableGroup.value.path)] : undefined)
// Grup Tables yang gagal dimuat menampilkan galat, bukan memuat tanpa akhir (OT-07).
const tablesLoading = computed(() => !!tableGroup.value && !groupState.value?.items && !groupState.value?.error)

// Filter nama tabel di daftar: aturan pencocokan sama dengan panel Columns.
const filter = ref('')
const filtering = computed(() => filter.value.trim() !== '')
const shown = computed(() => tables.value.filter((t) => columnMatches(t.name, filter.value)))

const summary = computed(() => groups.value.filter((g) => g.detail !== '0').map((g) => `${g.detail ?? '?'} ${g.detail === '1' ? g.name.toLowerCase().replace(/s$/, '') : g.name.toLowerCase()}`).join(' · '))
const empty = computed(() => !!st.value?.items && !schemas.value.length && !tablesLoading.value && !tables.value.length
  && groups.value.every((g) => !g.detail || g.detail === '0'))

// Ukuran dan index (KD-O1). Gagal tidak menghalangi daftar tabel: kolomnya kosong.
const stats = ref<Map<string, TableStat> | null>(null)
async function loadStats(): Promise<void> {
  try { stats.value = new Map((await dbTableStats(props.connId, props.path)).map((x) => [x.name, x])) }
  catch { stats.value = null }
}

// Migrate hanya untuk koneksi yang ditautkan ke project Laravel.
const laravel = ref<MigrationProject | null>(null)
const migrating = ref(false)
const migrateError = ref('')
watch(empty, async (value) => {
  laravel.value = null
  if (!value || !conn.value?.link) return
  laravel.value = (await dbMigrationProjects(props.connId).catch(() => []))[0] ?? null
}, { immediate: true })

async function migrate(): Promise<void> {
  const project = laravel.value
  if (!project || migrating.value) return
  if (!(await confirm({ title: `Run migrations of ${project.name}?`, action: 'Run php artisan migrate',
    body: `Artisan uses the active environment of ${project.name}. Tables are created in the database that environment points to, so check that it is ${props.title}.` }))) return
  migrating.value = true
  migrateError.value = ''
  try {
    const result = await withWriteLock(props.connId, () => invoke<{ code: number | null }>('artisan_run', { projectId: project.id, args: ['migrate'], job: crypto.randomUUID() }))
    if (!result) return
    if (result.code === 0) toast('Migrations finished.')
    else migrateError.value = `php artisan migrate stopped with exit code ${result.code ?? 'unknown'}. The output is in Logs of the Kova main window.`
    await load(true)
  } catch (e) { migrateError.value = asDbError(e).message }
  finally { migrating.value = false }
}

async function load(force = false): Promise<void> {
  void loadStats()
  await loadChildren(props.connId, props.path, force)
  const g = tableGroup.value
  if (g) await loadChildren(props.connId, g.path, force)
}

watch(tableGroup, (g) => { if (g) void loadChildren(props.connId, g.path) })
onMounted(() => {
  void load()
  tabCommands.set(props.tabId, { refresh: () => void load(true) })
})
onActivated(() => tabCommands.set(props.tabId, { refresh: () => void load(true) }))
</script>

<template>
  <div class="ot">
    <div class="kd-row ot-h">
      <h2>{{ title }}</h2>
      <span class="kd-help">{{ summary }}</span>
      <span class="kd-sp"></span>
      <input v-if="tables.length" v-model="filter" type="search" class="kd-input ot-filter" placeholder="Filter tables" aria-label="Filter tables by name"
        @keydown.esc.stop="filter = ''" />
      <button type="button" class="kd-btn sm" title="New query on this database" @click="openQueryTab('', connId, path[0])"><Icon name="code" />New query</button>
      <button type="button" class="kd-btn sm" @click="openDiagram(connId, path[0])"><Icon name="schema" />ER diagram</button>
      <button type="button" class="kd-btn sm" title="Refresh (F5)" @click="load(true)"><Icon name="refresh" />Refresh</button>
    </div>

    <ErrorState
      v-if="st?.error" :error="st.error" :subject="title" :context="`Load ${title} on ${conn?.name}`" :conn="conn" @retry="load(true)"
    />
    <div v-else-if="!st || (st.loading && !st.items)" class="ot-skel" aria-busy="true" aria-label="Loading">
      <div v-for="i in 6" :key="i" class="kd-skel"><span class="skeleton" :style="{ width: 120 + (i * 37) % 90 + 'px', height: '10px' }"></span></div>
    </div>
    <div v-else-if="empty" class="kd-empty">
      <h3>{{ title }} has no tables yet</h3>
      <p v-if="laravel">This database belongs to {{ laravel.name }}. Run its migrations, or load tables from a .sql file.</p>
      <p v-else>Load tables from a .sql file, or create them with your migrations and press F5.</p>
      <p v-if="migrateError" class="kd-res err" role="alert">{{ migrateError }}</p>
      <div class="kd-row">
        <button v-if="laravel" type="button" class="kd-btn pri" :disabled="migrating" @click="migrate"><span v-if="migrating" class="kd-spin" aria-hidden="true"></span><Icon v-else name="play" />{{ migrating ? 'Running migrations…' : 'Run php artisan migrate' }}</button>
        <button type="button" class="kd-btn" :disabled="migrating" @click="db.fileRunner = true"><Icon name="file" />Run .sql file</button>
      </div>
    </div>
    <template v-else>
      <div v-if="schemas.length" class="kd-card ot-card">
        <table class="ot-t">
          <thead><tr><th>schema</th><th class="r">objects</th></tr></thead>
          <tbody>
            <tr v-for="s in schemas" :key="s.name">
              <td><button type="button" class="ot-link" @click="openObjectTab(connId, s.path, s.name)">{{ s.name }}</button></td>
              <td class="r">{{ s.detail ?? '' }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p v-if="tables.length" class="kd-help" role="status">
        {{ filtering ? `${shown.length} of ${tables.length} tables match` : `${tables.length} table${tables.length === 1 ? '' : 's'}` }}. Click a name to open its data. In the sidebar, a click opens a preview tab; Enter or double-click keeps it open.
      </p>
      <div v-if="tables.length && shown.length" class="kd-card ot-card">
        <table class="ot-t">
          <thead><tr><th>table</th><th class="r">rows</th><th class="r">size</th><th class="r">indexes</th></tr></thead>
          <tbody>
            <tr v-for="t in shown" :key="t.name">
              <td><button type="button" class="ot-link" :title="`Open data of ${t.name}`" @click="openTable(connId, tableRefFrom(t))">{{ t.name }}</button></td>
              <td class="r">{{ formatDetail(t.detail) }}</td>
              <td class="r">{{ formatBytes(stats?.get(t.name)?.bytes) }}</td>
              <td class="r">{{ t.kind === 'view' ? '' : stats?.get(t.name)?.indexes ?? '' }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p v-else-if="tables.length" class="kd-help">No table name contains "{{ filter }}". <button type="button" class="kd-btn sm quiet" @click="filter = ''">Clear filter</button></p>
      <ErrorState v-else-if="groupState?.error" :error="groupState.error" :subject="`Tables of ${title}`" :context="`Load tables of ${title} on ${conn?.name}`" :conn="conn" @retry="load(true)" />
      <p v-else-if="tablesLoading" class="kd-help kd-row"><span class="kd-spin" aria-hidden="true"></span>Loading tables…</p>
    </template>
  </div>
</template>

<style scoped>
.ot { padding: 16px 18px; display: flex; flex-direction: column; gap: 14px; overflow: auto; min-height: 0; flex: 1; }
.ot-h { flex-wrap: wrap; }
.ot-h h2 { margin: 0; font-size: 15px; font-weight: 600; }
.ot-card { overflow: hidden; }
.ot-t { width: 100%; border-collapse: collapse; font: 12px var(--font-mono); }
.ot-t th { text-align: left; font: 600 12px var(--font-sans); color: var(--text); padding: 5px 10px; border-bottom: 1px solid var(--border-strong); background: var(--surface); }
.ot-t td { padding: 4px 10px; border-bottom: 1px solid var(--border); }
.ot-t :is(th, td):not(:last-child) { border-right: 1px solid var(--border); }
.ot-t tr:last-child td { border-bottom: 0; }
.ot-t .r { text-align: right; font-variant-numeric: tabular-nums; }
.ot-link { border: 0; background: none; padding: 0; color: var(--text); font: inherit; text-align: left; }
.ot-link:hover { color: var(--accent); text-decoration: underline; }
.ot-link:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.ot-filter { width: 150px; height: 26px; }
.ot-skel { display: flex; flex-direction: column; gap: 6px; }
</style>
