<script setup lang="ts">
// Tab Dumps: dump() dan dd() dari dev server dan proses
// pendamping project ini, terbaru di atas. Tiap dump tampil sebagai pohon
// nilai yang bisa dibuka-tutup; teks CliDumper menjadi cadangan.
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import UiButton from '@/components/ui/UiButton.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import DumpTree from '@/components/DumpTree.vue'
import InspectorPanel from '@/components/InspectorPanel.vue'
import { useConfig } from '@/composables/useConfig'
import type { Dump, DumpsStatus } from '@/composables/useDumps'
import { filterDumps, type DumpKind } from '@/utils/dumps'
import type { Project } from '@/types/mise'

const props = defineProps<{ project: Project; running: boolean; profile?: boolean }>()
const emit = defineEmits<{ status: [s: DumpsStatus]; profile: [] }>()
const { updateProject } = useConfig()

/** Sama dengan KEEP di src-tauri/src/dumps/mod.rs. */
const KEEP = 200
const items = ref<Dump[]>([])
const status = ref<DumpsStatus | null>(null)
const paused = ref(false)
const error = ref('')
const kind = ref<DumpKind>('all')
/** Laravel: Dumps atau Requests (Inspector). */
const view = ref<'dumps' | 'requests'>('dumps')
const views = [
  { value: 'dumps', label: 'Dumps' },
  { value: 'requests', label: 'Requests' },
]
const inspector = ref<InstanceType<typeof InspectorPanel> | null>(null)
const query = ref('')
/** Dump yang ditampilkan sebagai teks, bukan pohon (kunci = waktu + indeks). */
const asText = ref(new Set<string>())

const on = computed(() => props.project.dumps !== false)
/** Saklar diubah saat project berjalan: berlaku setelah restart. */
const changedWhileRunning = ref(false)
const newest = computed(() => [...items.value].reverse())
const shown = computed(() => filterDumps(newest.value, kind.value, query.value))
const kinds = [
  { value: 'all', label: 'All' },
  { value: 'request', label: 'Requests' },
  { value: 'command', label: 'Commands' },
]

async function refresh(): Promise<void> {
  try {
    status.value = await invoke<DumpsStatus>('dumps_status', { projectId: props.project.id, projectPath: props.project.path })
    emit('status', status.value)
    if (!paused.value) items.value = await invoke<Dump[]>('dumps_list', { projectId: props.project.id })
  } catch (e) {
    error.value = String(e)
  }
}

async function clear(): Promise<void> {
  await invoke('dumps_clear', { projectId: props.project.id })
  items.value = []
  inspector.value?.clear()
}

const echo = computed(() => props.project.dumpsEcho === true)
async function toggleEcho(): Promise<void> {
  error.value = ''
  try {
    await updateProject(props.project.id, { dumpsEcho: !echo.value })
    changedWhileRunning.value = props.running
  } catch (e) {
    error.value = `Could not save: ${String(e)}`
  }
}

async function toggleProject(): Promise<void> {
  error.value = ''
  try {
    await updateProject(props.project.id, { dumps: on.value ? false : null })
    changedWhileRunning.value = props.running
  } catch (e) {
    error.value = `Could not save: ${String(e)}`
  }
}

async function openSource(d: Dump): Promise<void> {
  if (!d.file) return
  error.value = ''
  try {
    await invoke('dumps_open_source', { projectPath: props.project.path, file: d.file, line: d.line })
  } catch (e) {
    error.value = String(e)
  }
}

function keyOf(d: Dump): string {
  return `${d.time}-${d.client}-${d.line ?? 0}`
}
function toggleView(d: Dump): void {
  const k = keyOf(d)
  const next = new Set(asText.value)
  if (next.has(k)) next.delete(k)
  else next.add(k)
  asText.value = next
}

function where(d: Dump): string {
  if (d.request?.uri) return `${d.request.method ?? ''} ${d.request.uri}`.trim()
  if (d.command) return d.command
  return ''
}
function rel(file: string): string {
  const root = props.project.path.replace(/[\\/]+$/, '')
  return file.toLowerCase().startsWith(root.toLowerCase()) ? file.slice(root.length + 1) : file
}
function clock(t: number): string {
  return new Date(t * 1000).toLocaleTimeString([], { hour12: false })
}

const stateText = computed(() => {
  const s = status.value
  if (!on.value) return 'Off for this project.'
  if (!s) return ''
  if (s.state === 'listening') return `Listening · PHP ${s.php ?? '?'}${s.varDumper ? ` · var-dumper ${s.varDumper}` : ''}`
  if (s.state === 'starting') return 'Starting the receiver…'
  if (s.state === 'failed') return `Receiver stopped: ${s.error ?? 'unknown error'}`
  return props.running ? 'Restart the project to start catching dumps.' : 'Start the project to catch dumps.'
})

let offNew: UnlistenFn | null = null
let offStatus: UnlistenFn | null = null
onMounted(async () => {
  await refresh()
  offNew = await listen<{ projectId: string; dump: Dump }>('dumps://new', ({ payload }) => {
    if (payload.projectId !== props.project.id || paused.value) return
    items.value.push(payload.dump)
    if (items.value.length > KEEP) items.value.shift()
  })
  offStatus = await listen<{ projectId: string }>('dumps://status', ({ payload }) => {
    if (payload.projectId === props.project.id) void refresh()
  })
})
watch(() => props.project.id, () => {
  items.value = []
  view.value = 'dumps'
  changedWhileRunning.value = false
  void refresh()
})
watch(() => props.running, (r) => { if (!r) changedWhileRunning.value = false })
watch(paused, (p) => { if (!p) void refresh() })
onBeforeUnmount(() => { offNew?.(); offStatus?.() })
</script>

<template>
  <div class="dp">
    <div class="dp-bar">
      <UiSegmented v-if="status?.laravel" v-model="view" :options="views" label="Show" />
      <UiSegmented v-if="view === 'dumps' && items.length" v-model="kind" :options="kinds" label="Show dumps from" />
      <UiInput
        v-if="items.length || view === 'requests'"
        v-model="query"
        class="dp-search"
        type="search"
        :aria-label="view === 'dumps' ? 'Search dumps' : 'Search requests'"
        :placeholder="view === 'dumps' ? 'Search dumps' : 'Search requests, SQL, logs'"
      />
      <span class="dp-end">
        <UiButton :aria-pressed="paused" @click="paused = !paused">{{ paused ? 'Resume' : 'Pause' }}</UiButton>
        <UiButton variant="quiet" :disabled="!items.length && !inspector?.count" @click="clear">Clear</UiButton>
      </span>
    </div>
    <details class="dp-set" :open="!on || status?.state === 'failed'">
      <summary><span class="dp-state" :class="status?.state" role="status">{{ stateText }}</span><span v-if="changedWhileRunning" class="dp-hint">Restart {{ project.name }} to apply.</span><span class="dp-more">Settings</span></summary>
      <div class="dp-switch">
        <UiToggle size="sm" label="Catch dumps for this project" :on="on" @click="toggleProject" />
        <span>Catch dumps for this project</span>
      </div>
      <div v-if="status?.laravel && on" class="dp-switch">
        <UiToggle size="sm" label="Also show dumps in the page" :on="echo" @click="toggleEcho" />
        <span>Also show dumps in the page</span>
        <span class="dp-hint dp-hint--dim">dump() and dd() appear here and in the page or terminal. Needs the Inspector (composer install).</span>
      </div>
    </details>
    <p v-if="error" class="dp-err" role="alert">{{ error }}</p>
    <InspectorPanel
      v-if="view === 'requests' && status?.laravel"
      ref="inspector"
      :project="project"
      :running="running"
      :paused="paused"
      :query="query"
      :can-profile="!!profile"
      :dumps="items"
      :starting="status?.state === 'starting'"
      :port="status?.port"
      @profile="emit('profile')"
    />
    <EmptyState v-else-if="!newest.length" title="No dumps yet" icon="lines">
      Call <code class="dp-code">dump($value)</code> or <code class="dp-code">dd($value)</code> in this project; they show up here instead of in the page.
    </EmptyState>
    <p v-else-if="!shown.length" class="dp-empty">No dump matches these filters.</p>
    <ol v-else class="dp-list">
      <li v-for="d in shown" :key="keyOf(d)" class="dp-item">
        <div class="dp-meta">
          <span class="dp-time">{{ clock(d.time) }}</span>
          <span v-if="where(d)" class="dp-where" :title="where(d)">{{ where(d) }}</span>
          <button v-if="d.file" type="button" class="dp-src" :title="`Open ${d.file} in VS Code`" @click="openSource(d)">
            {{ rel(d.file) }}<template v-if="d.line">:{{ d.line }}</template>
          </button>
          <span v-else-if="d.name" class="dp-src dp-src--plain">{{ d.name }}<template v-if="d.line">:{{ d.line }}</template></span>
          <button
            v-if="d.tree"
            type="button"
            class="dp-view"
            :aria-pressed="asText.has(keyOf(d))"
            @click="toggleView(d)"
          >{{ asText.has(keyOf(d)) ? 'Tree' : 'Text' }}</button>
        </div>
        <ul v-if="d.tree && !asText.has(keyOf(d))" class="dp-tree" role="tree" :aria-label="`Dump at ${clock(d.time)}`">
          <DumpTree :node="d.tree" />
        </ul>
        <pre v-else class="dp-text">{{ d.text }}</pre>
        <p v-if="d.cut" class="dp-cut">Text cut at 256 KB.</p>
      </li>
    </ol>
  </div>
</template>

<style scoped>
.dp { display: flex; flex-direction: column; gap: var(--space-3); min-width: 0; }
.dp-bar { display: flex; flex-wrap: wrap; gap: var(--space-2); align-items: center; }
.dp-end { display: flex; gap: var(--space-1); margin-left: auto; }
.dp-set { font-size: var(--text-xs); color: var(--muted); }
.dp-set summary { display: flex; flex-wrap: wrap; gap: var(--space-2); cursor: pointer; list-style: none; }
.dp-set summary::-webkit-details-marker { display: none; }
.dp-set summary:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.dp-set .dp-switch { margin-top: var(--space-2); }
.dp-more { color: var(--accent); }
.dp-code { font-family: var(--font-mono); font-size: var(--text-xs); }
.dp-state { margin-right: auto; font-size: var(--text-xs); color: var(--muted); }
.dp-state.failed { color: var(--red); }
.dp-switch { display: flex; gap: var(--space-2); align-items: center; font-size: var(--text-xs); color: var(--muted); flex-wrap: wrap; }
.dp-hint { color: var(--amber); }
.dp-hint--dim { color: var(--faint); flex-basis: 100%; }
.dp-search { flex: 1; min-width: 140px; }
.dp-err { margin: 0; color: var(--red); font-size: var(--text-xs); }
.dp-empty { margin: 0; color: var(--muted); font-size: var(--text-sm); }
.dp-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-2); }
.dp-item { border: 1px solid var(--border); border-radius: var(--radius-xs); background: var(--bg-sunken); min-width: 0; }
.dp-meta { display: flex; gap: var(--space-2); align-items: baseline; padding: 6px 10px; border-bottom: 1px solid var(--border); font-size: var(--text-xs); min-width: 0; }
.dp-time { color: var(--faint); font-variant-numeric: tabular-nums; }
.dp-where { color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.dp-src { margin-left: auto; flex: none; max-width: 50%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; border: 0; background: none; padding: 0; color: var(--accent); font: inherit; font-family: var(--font-mono); cursor: pointer; }
.dp-src--plain { color: var(--muted); cursor: default; }
.dp-src:hover { text-decoration: underline; }
.dp-src:focus-visible, .dp-view:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
.dp-view { flex: none; border: 1px solid var(--border-strong); border-radius: var(--radius-xs); background: none; padding: 0 6px; color: var(--muted); font: inherit; cursor: pointer; }
.dp-view:hover { color: var(--text); }
.dp-tree { margin: 0; padding: 8px 10px; font-family: var(--font-mono); font-size: var(--text-xs); max-height: 420px; overflow: auto; }
.dp-text { margin: 0; padding: 8px 10px; font-family: var(--font-mono); font-size: var(--text-xs); line-height: 1.5; white-space: pre-wrap; overflow-wrap: anywhere; max-height: 320px; overflow: auto; color: var(--text); }
.dp-cut { margin: 0; padding: 0 10px 6px; color: var(--faint); font-size: var(--text-xs); }
</style>
