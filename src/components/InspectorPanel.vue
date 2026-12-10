<script setup lang="ts">
// Inspector Laravel: satu baris per request atau job, dibuka menjadi tab
// Queries, Views, Timeline dan Request. Penanda query lambat, duplikat dan
// N+1 dengan saran (canvas NB1); Only slow dan tab Views (NB2); timeline,
// Replay dan Copy as curl (NB3, NB4); keadaan kosong dan gagal (NB5).
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { openUrl } from '@tauri-apps/plugin-opener'
import UiIcon from '@/components/ui/UiIcon.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiModal from '@/components/ui/UiModal.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import { editorSpike, openEditor } from '@/editor/api'
import { useToast } from '@/composables/useToast'
import { projectExplain } from '@/database/projectExplain'
import { useProjectActions } from '@/composables/useProjectActions'
import type { Project } from '@/types/mise'
import {
  SLOW_DEFAULT_MS, batchMarks, curlCommand, eagerLoadHint, formatBinding, markQueries, queryMark, summarize, timeline, timelineNote,
  type InspectBatch, type InspectEvent, type QueryMarks,
} from '@/utils/inspector'

const props = defineProps<{ project: Project; running: boolean; paused: boolean; query: string; canProfile?: boolean }>()
/** N-E: rekam request berikutnya dengan xhprof (tab Profile). */
const emit = defineEmits<{ profile: [] }>()
const toast = useToast()
const actions = useProjectActions()
function explainQuery(event: InspectEvent): void {
  if (!event.sql) return
  projectExplain.value = { projectId: props.project.id, sql: event.sql, bindings: event.bindings ?? [] }
  actions.detailTab.value = 'database'
}

/** Sama dengan KEEP_BATCHES di src-tauri/src/dumps/mod.rs. */
const KEEP = 100
const batches = ref<InspectBatch[]>([])
const openId = ref<string | null>(null)
type Tab = 'queries' | 'views' | 'timeline' | 'request'
const tab = ref<Tab>('queries')

// Ambang lambat dan Only slow per project: kenyamanan di browser storage.
const KEY = () => `kova.inspector.${props.project.id}`
function readPrefs(): { slowMs: number; onlySlow: boolean } {
  try {
    const v = JSON.parse(localStorage.getItem(KEY()) ?? '{}') as { slowMs?: number; onlySlow?: boolean }
    return { slowMs: typeof v.slowMs === 'number' && v.slowMs > 0 ? v.slowMs : SLOW_DEFAULT_MS, onlySlow: !!v.onlySlow }
  } catch {
    return { slowMs: SLOW_DEFAULT_MS, onlySlow: false }
  }
}
const prefs = ref(readPrefs())
watch(prefs, (p) => {
  try { localStorage.setItem(KEY(), JSON.stringify(p)) } catch { /* tanpa storage: hanya sesi ini */ }
}, { deep: true })

async function load(): Promise<void> {
  batches.value = await invoke<InspectBatch[]>('dumps_inspect_list', { projectId: props.project.id }).catch(() => [])
}

const searched = computed(() => {
  const q = props.query.trim().toLowerCase()
  const list = [...batches.value].reverse()
  if (!q) return list
  return list.filter((b) => summarize(b).title.toLowerCase().includes(q) || b.events.some((e) => JSON.stringify(e).toLowerCase().includes(q)))
})
const shown = computed(() => (prefs.value.onlySlow ? searched.value.filter((b) => batchMarks(b, prefs.value.slowMs).slow > 0) : searched.value))

const openBatch = computed(() => shown.value.find((b) => b.id === openId.value) ?? null)
const marks = computed<QueryMarks | null>(() => (openBatch.value ? markQueries(openBatch.value.events, prefs.value.slowMs) : null))
const queries = computed(() => openBatch.value?.events.filter((e) => e.type === 'query') ?? [])
const views = computed(() => {
  // Satu baris per view: berapa kali dirender, data dari render pertama.
  const map = new Map<string, { e: InspectEvent; times: number }>()
  for (const e of openBatch.value?.events ?? []) {
    if (e.type !== 'view' || !e.name) continue
    const v = map.get(e.name)
    if (v) v.times++
    else map.set(e.name, { e, times: 1 })
  }
  return [...map.values()]
})
const openView = ref<string | null>(null)
const segments = computed(() => (openBatch.value ? timeline(openBatch.value) : []))
const totalMs = computed(() => Math.max(1, openBatch.value?.ms ?? 1))

function toggle(id: string): void {
  openId.value = openId.value === id ? null : id
  tab.value = 'queries'
  openView.value = null
}

function clock(t: number): string {
  return new Date(t * 1000).toLocaleTimeString([], { hour12: false })
}

function rowMarks(b: InspectBatch): string[] {
  const m = batchMarks(b, prefs.value.slowMs)
  const out: string[] = []
  if (m.slow) out.push(`${m.slow} slow`)
  if (m.nPlusOne) out.push(`N+1 ×${m.nPlusOne}`)
  if (m.dup) out.push(`dup ×${m.dup}`)
  return out
}

async function openLine(file?: string, line?: number): Promise<void> {
  if (!file) return
  const full = /^([a-z]:[\\/]|\/)/i.test(file) ? file : `${props.project.path.replace(/[\\/]+$/, '')}/${file}`
  try {
    if (editorSpike.value) await openEditor(props.project.path, full, line ?? null)
    else await invoke('dumps_open_source', { projectPath: props.project.path, file: full, line: line ?? null })
  } catch (e) {
    toast.error(`Could not open ${file}: ${String(e)}`)
  }
}

// ---------- Copy as curl dan Replay
async function copyCurl(b: InspectBatch): Promise<void> {
  const c = b.request ? curlCommand(b.request, props.project.port ?? 0) : null
  if (!c) return
  try {
    await navigator.clipboard.writeText(c)
    toast.show('curl command copied')
  } catch {
    toast.error('Could not copy to the clipboard')
  }
}

const confirming = ref<InspectBatch | null>(null)
const replaying = ref(false)
const replayError = ref<{ batch: InspectBatch; text: string; stopped: boolean } | null>(null)

function replay(b: InspectBatch): void {
  // GET langsung; selain GET menunggu konfirmasi (NB4).
  if ((b.request?.method ?? 'GET').toUpperCase() === 'GET') void doReplay(b)
  else confirming.value = b
}

async function doReplay(b: InspectBatch): Promise<void> {
  confirming.value = null
  replayError.value = null
  replaying.value = true
  try {
    const r = await invoke<{ status: number }>('inspector_replay', { projectId: props.project.id, batchId: b.id })
    if (r.status === 419) {
      replayError.value = { batch: b, text: 'Replay answered 419: the captured session expired. Log in again in the browser, then replay a newer request.', stopped: false }
    } else {
      toast.show(`Replayed ${b.request?.method} ${b.request?.uri}: ${r.status}. It shows up in Requests as a replay.`)
    }
  } catch (e) {
    const text = String(e)
    replayError.value = { batch: b, text: text.replace(/^stopped: /, ''), stopped: text.startsWith('stopped:') }
  } finally {
    replaying.value = false
  }
}

async function startAndReplay(): Promise<void> {
  const b = replayError.value?.batch
  replayError.value = null
  if (!b) return
  await actions.start(props.project)
  // Beri dev server waktu sampai port menjawab; Replay sendiri melaporkan bila belum.
  window.setTimeout(() => void doReplay(b), 3000)
}

async function openSite(): Promise<void> {
  await openUrl(`http://localhost:${props.project.port}`).catch(() => undefined)
}

const segColor: Record<string, string> = {
  boot: 'var(--muted)', route: 'var(--muted)', query: 'var(--accent)', view: 'var(--green)', mail: 'var(--amber)',
  job: 'var(--amber)', log: 'var(--faint)', exception: 'var(--red)', response: 'var(--muted)',
}

let off: UnlistenFn | null = null
onMounted(async () => {
  await load()
  off = await listen<{ projectId: string; batch: InspectBatch }>('dumps://inspect', ({ payload }) => {
    if (payload.projectId !== props.project.id || props.paused) return
    batches.value.push(payload.batch)
    if (batches.value.length > KEEP) batches.value.shift()
  })
})
watch(() => props.project.id, () => { openId.value = null; prefs.value = readPrefs(); void load() })
watch(() => props.paused, (p) => { if (!p) void load() })
onBeforeUnmount(() => off?.())
defineExpose({ clear: () => { batches.value = [] }, count: computed(() => batches.value.length) })
</script>

<template>
  <div class="ip">
    <div class="ip-bar">
      <label class="ip-slow">Slow at ≥
        <input v-model.number="prefs.slowMs" type="number" min="1" max="60000" step="10" aria-label="Slow query threshold in milliseconds" />
        ms
      </label>
      <span class="ip-only">
        <UiToggle size="sm" label="Only slow" :on="prefs.onlySlow" @click="prefs.onlySlow = !prefs.onlySlow" />
        <span>Only slow</span>
      </span>
      <span v-if="prefs.onlySlow && batches.length" class="ip-dim">Showing {{ shown.length }} of {{ searched.length }} requests with a query at {{ prefs.slowMs }} ms or more</span>
      <span class="ip-sp"></span>
      <UiButton v-if="canProfile" size="sm" title="Record the next request to this project with xhprof, then show where the time went" @click="emit('profile')">Profile next request</UiButton>
    </div>

    <div v-if="replayError" class="ip-state ip-state--err" role="alert">
      <b>Couldn't replay {{ replayError.batch.request?.method }} {{ replayError.batch.request?.uri }}</b>
      <span>{{ replayError.text }}</span>
      <span class="ip-acts">
        <UiButton v-if="replayError.stopped" size="sm" variant="accent" @click="startAndReplay">Start and replay</UiButton>
        <UiButton size="sm" @click="copyCurl(replayError.batch)">Copy as curl</UiButton>
        <UiButton size="sm" variant="quiet" @click="replayError = null">Dismiss</UiButton>
      </span>
    </div>

    <div v-if="!batches.length" class="ip-state">
      <b>No requests from {{ project.name }} yet</b>
      <span>Kova records each request while Catch dumps is on. Open a page of the site and it shows up here with its queries, views and timeline.</span>
      <span class="ip-acts"><UiButton v-if="running" size="sm" @click="openSite">Open localhost:{{ project.port }}</UiButton></span>
    </div>
    <div v-else-if="!shown.length && prefs.onlySlow && !query.trim()" class="ip-state">
      <b>No query took {{ prefs.slowMs }} ms or more</b>
      <span>All {{ searched.length }} requests stayed under the threshold. Lower it to see the slowest ones anyway.</span>
      <span class="ip-acts">
        <UiButton v-if="prefs.slowMs > 50" size="sm" @click="prefs.slowMs = 50">Set to 50 ms</UiButton>
        <UiButton size="sm" variant="quiet" @click="prefs.onlySlow = false">Turn off Only slow</UiButton>
      </span>
    </div>
    <p v-else-if="!shown.length" class="ip-dim">No request matches the search.</p>

    <ol v-else class="ip-list">
      <li v-for="b in shown" :key="b.id" class="ip-item" :class="{ 'ip-item--bad': summarize(b).failed }">
        <button type="button" class="ip-head" :aria-expanded="openId === b.id" @click="toggle(b.id)">
          <UiIcon name="chevron" class="ip-chev" :class="{ 'ip-chev--open': openId === b.id }" />
          <span v-if="b.request?.method" class="ip-meth" :class="`ip-meth--${b.request.method.toLowerCase()}`">{{ b.request.method }}</span>
          <span class="ip-title">{{ b.request?.uri ?? summarize(b).title }}<template v-if="b.request?.action"> · {{ b.request.action }}</template></span>
          <span v-if="b.request?.replay" class="ip-chip">replay</span>
          <span v-for="m in rowMarks(b)" :key="m" class="ip-chip ip-chip--warn">{{ m }}</span>
          <span v-if="b.status" class="ip-status">{{ b.status }}</span>
          <span class="ip-ms">{{ Math.round(b.ms) }} ms</span>
          <span class="ip-time">{{ clock(b.time) }}</span>
        </button>

        <div v-if="openId === b.id" class="ip-open">
          <div class="ip-tabs" role="tablist" aria-label="Request details">
            <button v-for="t in (['queries', 'views', 'timeline', 'request'] as Tab[])" :key="t" type="button" role="tab" class="ip-tab" :aria-selected="tab === t" @click="tab = t">
              {{ t === 'queries' ? `Queries ${queries.length}` : t === 'views' ? `Views ${views.length}` : t === 'timeline' ? 'Timeline' : 'Request' }}
            </button>
            <span class="ip-sp"></span>
            <template v-if="b.request?.uri">
              <UiButton size="sm" variant="quiet" @click="copyCurl(b)">Copy as curl</UiButton>
              <UiButton size="sm" :loading="replaying" @click="replay(b)">Replay</UiButton>
            </template>
          </div>

          <!-- Queries (NB1) -->
          <ol v-if="tab === 'queries'" class="ip-qs" role="tabpanel">
            <li v-for="(e, i) in queries" :key="i" class="ip-q" :class="{ 'ip-q--flag': marks && (queryMark(marks, e).slow || queryMark(marks, e).nPlusOne || queryMark(marks, e).dup) }">
              <div class="ip-qhead">
                <span v-if="marks && queryMark(marks, e).slow" class="ip-chip ip-chip--warn">slow</span>
                <span v-if="marks && queryMark(marks, e).nPlusOne" class="ip-chip ip-chip--warn">N+1 ×{{ queryMark(marks, e).nPlusOne }}</span>
                <span v-else-if="marks && queryMark(marks, e).dup" class="ip-chip">dup ×{{ queryMark(marks, e).dup }}</span>
                <code class="ip-sql">{{ e.sql }}</code>
                <button v-if="e.sql && props.project.path && marks && queryMark(marks, e).slow" class="ip-link" type="button" @click="explainQuery(e)">Explain</button>
                <span class="ip-qms" :class="{ 'ip-bad': marks && queryMark(marks, e).slow }">{{ e.ms }} ms</span>
              </div>
              <span v-if="e.bindings?.length" class="ip-dim ip-mono">[{{ e.bindings.map(formatBinding).join(', ') }}]</span>
              <span v-if="marks && queryMark(marks, e).nPlusOne && eagerLoadHint(e.sql ?? '')" class="ip-hint">
                Same query once per row. Load it together with the parent: <code>{{ eagerLoadHint(e.sql ?? '') }}</code>
              </span>
              <button v-if="e.file" type="button" class="ip-link" @click="openLine(e.file, e.line)">in {{ e.file }}:{{ e.line }} · Open line</button>
            </li>
            <li v-if="!queries.length" class="ip-dim">No queries in this request.</li>
            <li v-else class="ip-dim">{{ queries.length }} queries · {{ Math.round(queries.reduce((s, e) => s + (e.ms ?? 0), 0)) }} ms in the database</li>
          </ol>

          <!-- Views (NB2) -->
          <div v-else-if="tab === 'views'" role="tabpanel">
            <table v-if="views.length" class="ip-table">
              <thead><tr><th scope="col">View</th><th scope="col">Data passed</th><th scope="col">Times</th><th scope="col"><span class="sr-only">Open</span></th></tr></thead>
              <tbody>
                <template v-for="v in views" :key="v.e.name">
                  <tr>
                    <td><button type="button" class="ip-link ip-mono" :aria-expanded="openView === v.e.name" @click="openView = openView === v.e.name ? null : v.e.name!">{{ v.e.name }}</button></td>
                    <td class="ip-dim ip-mono">{{ Object.entries(v.e.data ?? {}).map(([k, x]) => `$${k} ${x.split(' ')[0]}`).join(' · ') || 'no data' }}</td>
                    <td>{{ v.times }}</td>
                    <td><UiButton v-if="v.e.file" size="sm" variant="quiet" @click="openLine(v.e.file, 1)">Open</UiButton></td>
                  </tr>
                  <tr v-if="openView === v.e.name">
                    <td colspan="4">
                      <pre class="ip-data">{{ Object.entries(v.e.data ?? {}).map(([k, x]) => `$${k.padEnd(10)} ${x}`).join('\n') || 'No data passed.' }}</pre>
                    </td>
                  </tr>
                </template>
              </tbody>
            </table>
            <p v-else class="ip-dim">No views were rendered (JSON or redirect response).</p>
            <p class="ip-dim">Render time per view is not measured; the timeline shows when each view started.</p>
          </div>

          <!-- Timeline (NB3) -->
          <div v-else-if="tab === 'timeline'" role="tabpanel" class="ip-tl">
            <div v-for="(s, i) in segments" :key="i" class="ip-seg">
              <span class="ip-seg-k">{{ s.label }}</span>
              <span class="ip-seg-d" :title="s.detail">{{ s.detail }}</span>
              <span class="ip-seg-bar" aria-hidden="true">
                <span :style="{ left: `${(s.start / totalMs) * 100}%`, width: `${Math.max(0.6, (s.ms / totalMs) * 100)}%`, background: segColor[s.kind] }"></span>
              </span>
              <span class="ip-seg-ms">{{ s.ms ? `${Math.round(s.ms)} ms` : '' }}</span>
            </div>
            <p v-if="timelineNote(b)" class="ip-hint">{{ timelineNote(b) }}</p>
          </div>

          <!-- Request (NB3, NB4) -->
          <dl v-else class="ip-req" role="tabpanel">
            <template v-if="b.request?.uri">
              <dt>Method</dt><dd>{{ b.request.method }}</dd>
              <dt>Path</dt><dd class="ip-mono">{{ b.request.uri }}</dd>
              <template v-if="b.request.fields?.length"><dt>Body</dt><dd class="ip-mono">{{ b.request.fields.join(', ') }}</dd></template>
              <template v-if="b.request.bodySkipped"><dt>Body</dt><dd>not recorded ({{ b.request.bodySkipped }}), so Replay is off</dd></template>
              <dt>Headers</dt><dd>{{ Object.keys(b.request.headers ?? {}).length }}</dd>
              <dt>Cookies</dt><dd class="ip-mono">{{ Object.keys(b.request.cookies ?? {}).join(', ') || 'none' }}</dd>
            </template>
            <template v-else><dt>Job</dt><dd>{{ b.request?.job ?? b.command }}</dd></template>
          </dl>
        </div>
      </li>
    </ol>

    <UiModal :open="!!confirming" :title="`Replay ${confirming?.request?.method} ${confirming?.request?.uri}?`" size="sm" @close="confirming = null">
      <template v-if="confirming">
        <p>This runs the action again on {{ project.name }}. It can send email again (to Mailpit) and write to the database again.</p>
        <dl class="ip-req">
          <dt>Method</dt><dd>{{ confirming.request?.method }}</dd>
          <dt>Body</dt><dd class="ip-mono">{{ confirming.request?.fields?.join(', ') || 'empty' }}</dd>
          <dt>Headers</dt><dd>{{ Object.keys(confirming.request?.headers ?? {}).length }}, same as captured</dd>
          <dt>Cookies</dt><dd class="ip-mono">{{ Object.keys(confirming.request?.cookies ?? {}).join(', ') || 'none' }}</dd>
        </dl>
        <p class="ip-dim">If the session has expired, Laravel answers 419. The replay then shows up in Requests like any other.</p>
      </template>
      <template #footer>
        <UiButton size="md" data-autofocus @click="confirming = null">Cancel</UiButton>
        <UiButton size="md" variant="accent" @click="confirming && doReplay(confirming)">Replay {{ confirming?.request?.method }}</UiButton>
      </template>
    </UiModal>
  </div>
</template>

<style scoped>
.ip { display: flex; flex-direction: column; gap: var(--space-2); min-width: 0; }
.ip-bar { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-3); font-size: var(--text-xs); color: var(--muted); }
.ip-slow { display: inline-flex; align-items: center; gap: 6px; }
.ip-slow input { width: 64px; padding: 2px 6px; border: 1px solid var(--border); border-radius: var(--radius-xs); background: var(--bg-sunken); color: var(--text); font: inherit; }
.ip-only { display: inline-flex; align-items: center; gap: 6px; }
.ip-state { display: flex; flex-direction: column; gap: 4px; padding: 10px 12px; border: 1px dashed var(--border); border-radius: var(--radius-sm); font-size: var(--text-sm); }
.ip-state span { color: var(--muted); font-size: var(--text-xs); }
.ip-state--err { border-style: solid; border-color: var(--red); }
.ip-acts { display: flex; gap: var(--space-2); margin-top: 4px; }
.ip-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-2); }
.ip-item { border: 1px solid var(--border); border-radius: var(--radius-xs); background: var(--bg-sunken); min-width: 0; }
.ip-item--bad { border-color: var(--red); }
.ip-head { width: 100%; display: flex; flex-wrap: wrap; gap: 4px var(--space-2); align-items: baseline; padding: 6px 10px; border: 0; background: none; color: var(--text); font: inherit; font-size: var(--text-xs); text-align: left; cursor: pointer; }
.ip-head:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ip-chev { align-self: center; color: var(--muted); transition: transform var(--dur-fast) var(--ease); }
.ip-chev--open { transform: rotate(90deg); }
.ip-meth { font: 600 10px var(--font-mono); padding: 1px 5px; border-radius: 4px; border: 1px solid var(--border); }
.ip-meth--post, .ip-meth--put, .ip-meth--patch { color: var(--amber); }
.ip-meth--delete { color: var(--red); }
.ip-title { font-family: var(--font-mono); min-width: 0; overflow-wrap: anywhere; flex: 1; }
.ip-chip { font-size: 10px; padding: 1px 6px; border-radius: 999px; border: 1px solid var(--border); color: var(--muted); }
.ip-chip--warn { color: var(--amber); border-color: color-mix(in srgb, var(--amber) 50%, transparent); }
.ip-time, .ip-ms, .ip-status { color: var(--faint); font-variant-numeric: tabular-nums; font-family: var(--font-mono); }
.ip-open { padding: 0 10px 10px; display: flex; flex-direction: column; gap: var(--space-2); font-size: var(--text-xs); }
.ip-tabs { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; border-bottom: 1px solid var(--border); }
.ip-tab { background: none; border: 0; border-bottom: 2px solid transparent; padding: 6px 8px; color: var(--muted); font: inherit; cursor: pointer; }
.ip-tab[aria-selected='true'] { color: var(--text); border-bottom-color: var(--accent); }
.ip-tab:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ip-sp { flex: 1; }
.ip-qs { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
.ip-q { display: flex; flex-direction: column; gap: 2px; padding: 6px 8px; border: 1px solid var(--border); border-radius: var(--radius-xs); }
.ip-q--flag { border-color: color-mix(in srgb, var(--amber) 50%, transparent); }
.ip-qhead { display: flex; gap: var(--space-2); align-items: baseline; }
.ip-sql, .ip-mono { font-family: var(--font-mono); overflow-wrap: anywhere; white-space: pre-wrap; }
.ip-sql { flex: 1; }
.ip-qms { font-family: var(--font-mono); color: var(--faint); white-space: nowrap; }
.ip-hint { color: var(--amber); }
.ip-hint code { font-family: var(--font-mono); color: var(--text); }
.ip-link { align-self: flex-start; background: none; border: 0; padding: 0; color: var(--accent); font: inherit; cursor: pointer; text-decoration: underline; text-underline-offset: 2px; text-align: left; }
.ip-dim { color: var(--faint); overflow-wrap: anywhere; margin: 0; }
.ip-bad { color: var(--red); }
.ip-table { width: 100%; border-collapse: collapse; }
.ip-table th { text-align: left; font-weight: 500; color: var(--muted); padding: 4px 6px; border-bottom: 1px solid var(--border); }
.ip-table td { padding: 4px 6px; border-bottom: 1px solid var(--border); vertical-align: top; }
.ip-data { margin: 0; font-family: var(--font-mono); white-space: pre-wrap; color: var(--muted); }
.ip-tl { display: flex; flex-direction: column; gap: 3px; }
.ip-seg { display: grid; grid-template-columns: 72px minmax(0, 1.2fr) minmax(0, 2fr) 56px; gap: var(--space-2); align-items: center; }
.ip-seg-k { color: var(--muted); }
.ip-seg-d { font-family: var(--font-mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ip-seg-bar { position: relative; height: 8px; background: var(--bg); border-radius: 2px; }
.ip-seg-bar span { position: absolute; top: 0; bottom: 0; border-radius: 2px; }
.ip-seg-ms { text-align: right; font-family: var(--font-mono); color: var(--faint); }
.ip-req { margin: 0; display: grid; grid-template-columns: 80px 1fr; gap: 4px var(--space-2); }
.ip-req dt { color: var(--muted); }
.ip-req dd { margin: 0; }
</style>
