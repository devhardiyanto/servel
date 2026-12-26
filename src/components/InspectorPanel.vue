<script setup lang="ts">
// Inspector Laravel: satu baris per request atau job, dibuka per tab.
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { openLocalhost } from '@/composables/openLocalhost'
import UiIcon from '@/components/ui/UiIcon.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiMethod from '@/components/ui/UiMethod.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBox from '@/components/ui/SkeletonBox.vue'
import type { Dump } from '@/composables/useDumps'
import InspectorRequest from '@/components/InspectorRequest.vue'
import UiModal from '@/components/ui/UiModal.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import { useToast } from '@/composables/useToast'
import { useProjectActions } from '@/composables/useProjectActions'
import type { Project } from '@/types/mise'
import { useInspectorPreferences } from '@/composables/useInspectorPreferences'
import { batchMarks, curlCommand, summarize, type InspectBatch } from '@/utils/inspector'

const props = defineProps<{ project: Project; running: boolean; paused: boolean; query: string; canProfile?: boolean; dumps: Dump[]; starting?: boolean; port?: number | null }>()
/** N-E: rekam request berikutnya dengan xhprof (tab Profile). */
const emit = defineEmits<{ profile: [] }>()
const toast = useToast()
const actions = useProjectActions()
/** Sama dengan KEEP_BATCHES di src-tauri/src/dumps/mod.rs. */
const KEEP = 100
const batches = ref<InspectBatch[]>([])
const openId = ref<string | null>(null)
const {
  prefs, readPrefs,
} = useInspectorPreferences(() => props.project.id)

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

function toggle(id: string): void {
  openId.value = openId.value === id ? null : id
}

function clock(t: number): string {
  return new Date(t * 1000).toLocaleTimeString([], { hour12: false })
}

function rowMarks(b: InspectBatch): { text: string; tone: string }[] {
  const m = batchMarks(b, prefs.value.slowMs)
  const mails = summarize(b).mails
  return [
    ...(m.slow ? [{ text: `${m.slow} slow`, tone: 'warn' }] : []),
    ...(m.nPlusOne ? [{ text: `N+1 ×${m.nPlusOne}`, tone: 'err' }] : []),
    ...(m.dup ? [{ text: `dup ×${m.dup}`, tone: 'warn' }] : []),
    ...(mails ? [{ text: `mail ${mails}`, tone: '' }] : []),
  ]
}

// Copy as curl dan Replay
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
const replayError = ref<{ batch: InspectBatch; text: string; stopped: boolean; expired?: boolean } | null>(null)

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
      replayError.value = { batch: b, text: 'The captured session expired. Log in again in the browser, then replay a newer request.', stopped: false, expired: true }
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
  const { id, port } = props.project
  const message = await openLocalhost(port, () => props.running && id === props.project.id && port === props.project.port)
  if (message) toast.error(message)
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

    <UiBanner v-if="replayError" :tone="replayError.expired ? 'warn' : 'err'" :title="replayError.expired ? 'Replay answered 419' : `Couldn't replay ${replayError.batch.request?.method} ${replayError.batch.request?.uri}`" dismissible @dismiss="replayError = null">
      {{ replayError.text }}
      <template #actions>
        <UiButton v-if="replayError.stopped" variant="accent" @click="startAndReplay">Start and replay</UiButton>
        <UiButton @click="copyCurl(replayError.batch)">Copy as curl</UiButton>
      </template>
    </UiBanner>

    <div v-if="starting && !batches.length" class="ip-start" role="status" aria-busy="true">
      <b>Starting the receiver{{ port ? ` on port ${port}` : '' }}</b>
      <span class="ip-dim">Requests made before this finishes aren't recorded.</span>
      <SkeletonBox v-for="n in 3" :key="n" width="100%" height="32px" />
    </div>
    <EmptyState v-else-if="!batches.length" :title="`No requests from ${project.name} yet`" icon="lines">
      Kova records each request while Catch dumps is on. Open a page of the site and it shows up here with its queries, views and timeline.
      <template v-if="running" #actions><UiButton variant="accent" size="md" @click="openSite"><UiIcon name="external" />Open localhost:{{ project.port }}</UiButton></template>
    </EmptyState>
    <EmptyState v-else-if="!shown.length && prefs.onlySlow && !query.trim()" :title="`No query took ${prefs.slowMs} ms or more`" icon="search">
      {{ searched.length === 1 ? 'The only request' : `All ${searched.length} requests` }} stayed under the threshold. Lower it to see the slowest ones anyway.
      <template #actions>
        <UiButton v-if="prefs.slowMs > 50" size="md" @click="prefs.slowMs = 50">Set to 50 ms</UiButton>
        <UiButton size="md" variant="quiet" @click="prefs.onlySlow = false">Turn off Only slow</UiButton>
      </template>
    </EmptyState>
    <p v-else-if="!shown.length" class="ip-dim">No request matches the search.</p>

    <ol v-else class="ip-list">
      <li v-for="b in shown" :key="b.id" class="ip-item" :class="{ 'ip-item--bad': summarize(b).failed }">
        <button type="button" class="ip-head" :aria-expanded="openId === b.id" @click="toggle(b.id)">
          <UiIcon name="chevron" class="ip-chev" :class="{ 'ip-chev--open': openId === b.id }" />
          <UiMethod v-if="b.request?.method" :method="b.request.method" />
          <span class="ip-title">{{ b.request?.uri ?? summarize(b).title }}<template v-if="b.request?.action"> · {{ b.request.action }}</template></span>
          <span v-if="b.request?.replay" class="ip-chip">replay</span>
          <span v-for="m in rowMarks(b)" :key="m.text" class="ip-chip" :class="m.tone && `ip-chip--${m.tone}`">{{ m.text }}</span>
          <span v-if="b.status" class="ip-status">{{ b.status }}</span>
          <span class="ip-ms">{{ Math.round(b.ms) }} ms</span>
          <span class="ip-time">{{ clock(b.time) }}</span>
        </button>

        <InspectorRequest v-if="openId === b.id" :project="project" :batch="b" :slow-ms="prefs.slowMs" :replaying="replaying" :dumps="dumps" @replay="replay(b)" @copy-curl="copyCurl(b)" />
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
        <UiBanner tone="info" title="If the session has expired, Laravel answers 419">The replay then shows up in Requests like any other.</UiBanner>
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
.ip-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-2); }
.ip-item { border: 1px solid var(--border); border-radius: var(--radius-xs); background: var(--bg-sunken); min-width: 0; }
.ip-item--bad { border-color: var(--red); }
.ip-head { width: 100%; display: flex; flex-wrap: wrap; gap: 4px var(--space-2); align-items: center; padding: 6px 10px; border: 0; background: none; color: var(--text); font: inherit; font-size: var(--text-xs); text-align: left; cursor: pointer; }
.ip-head:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ip-chev { align-self: center; color: var(--muted); transition: transform var(--dur-fast) var(--ease); }
.ip-chev--open { transform: rotate(90deg); }
.ip-title { font-family: var(--font-mono); min-width: 0; overflow-wrap: anywhere; flex: 1 1 220px; }
.ip-chip { display: inline-flex; align-items: center; height: 22px; flex: none; font-size: var(--text-xs); padding: 0 8px; border-radius: var(--radius-xs); border: 1px solid var(--border); color: var(--muted); white-space: nowrap; }
.ip-chip--warn { color: var(--amber); border-color: color-mix(in srgb, var(--amber) 45%, transparent); background: color-mix(in srgb, var(--amber) 8%, transparent); }
.ip-time, .ip-ms, .ip-status { color: var(--faint); font-variant-numeric: tabular-nums; font-family: var(--font-mono); }
.ip-sp { flex: 1; }
.ip-dim { color: var(--faint); overflow-wrap: anywhere; margin: 0; }
.ip-req { margin: 0; display: grid; grid-template-columns: 80px 1fr; gap: 4px var(--space-2); }
.ip-req dt { color: var(--muted); }
.ip-req dd { margin: 0; }
.ip-chip--err { color: var(--red); border-color: color-mix(in srgb, var(--red) 45%, transparent); background: color-mix(in srgb, var(--red) 8%, transparent); }
.ip-start { display: flex; flex-direction: column; gap: var(--space-2); font-size: var(--text-sm); }
</style>
