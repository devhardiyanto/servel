<script setup lang="ts">
// Inspector Laravel: satu baris per request atau job, dibuka menjadi
// linimasa query, job, mail, log, dan exception. Data dari penerima Dumps.
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import UiButton from '@/components/ui/UiButton.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import { formatBinding, repeatedQueries, summarize, summaryLine, type InspectBatch, type InspectEvent } from '@/utils/inspector'

const props = defineProps<{ projectId: string; paused: boolean; query: string; canProfile?: boolean }>()
/** N-E: rekam request berikutnya dengan xhprof (tab Profile). */
const emit = defineEmits<{ profile: [] }>()

/** Sama dengan KEEP_BATCHES di src-tauri/src/dumps/mod.rs. */
const KEEP = 100
const batches = ref<InspectBatch[]>([])
const open = ref(new Set<string>())

async function load(): Promise<void> {
  batches.value = await invoke<InspectBatch[]>('dumps_inspect_list', { projectId: props.projectId }).catch(() => [])
}

const shown = computed(() => {
  const q = props.query.trim().toLowerCase()
  const list = [...batches.value].reverse()
  if (!q) return list
  return list.filter((b) => {
    const s = summarize(b)
    return s.title.toLowerCase().includes(q) || b.events.some((e) => JSON.stringify(e).toLowerCase().includes(q))
  })
})

/** Pengulangan query per batch yang sedang dibuka (dihitung sekali). */
const repeats = computed(() => new Map(shown.value.filter((b) => open.value.has(b.id)).map((b) => [b.id, repeatedQueries(b.events)])))
function repeat(b: InspectBatch, e: InspectEvent): number {
  return repeats.value.get(b.id)?.get((e.sql ?? '').replace(/\s+/g, ' ').trim()) ?? 0
}

function toggle(id: string): void {
  const next = new Set(open.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  open.value = next
}

function clock(t: number): string {
  return new Date(t * 1000).toLocaleTimeString([], { hour12: false })
}

function label(e: InspectEvent): string {
  switch (e.type) {
    case 'query':
      return 'Query'
    case 'job':
      return e.state === 'failed' ? 'Job failed' : 'Job'
    case 'mail':
      return 'Mail'
    case 'log':
      return `Log · ${e.level ?? ''}`
    default:
      return 'Exception'
  }
}

let off: UnlistenFn | null = null
onMounted(async () => {
  await load()
  off = await listen<{ projectId: string; batch: InspectBatch }>('dumps://inspect', ({ payload }) => {
    if (payload.projectId !== props.projectId || props.paused) return
    batches.value.push(payload.batch)
    if (batches.value.length > KEEP) batches.value.shift()
  })
})
watch(() => props.projectId, () => { open.value = new Set(); void load() })
watch(() => props.paused, (p) => { if (!p) void load() })
onBeforeUnmount(() => off?.())
defineExpose({ clear: () => { batches.value = [] }, count: computed(() => batches.value.length) })
</script>

<template>
  <div class="ip">
    <div v-if="canProfile" class="ip-tools">
      <UiButton title="Record the next request to this project with xhprof, then show where the time went" @click="emit('profile')">
        Profile next request
      </UiButton>
    </div>
    <p v-if="!batches.length" class="ip-empty">
      No requests yet. Open a page or run a job in this project; its queries, jobs, mail, logs and exceptions show up here.
    </p>
    <p v-else-if="!shown.length" class="ip-empty">No request matches the search.</p>
    <ol v-else class="ip-list">
      <li v-for="b in shown" :key="b.id" class="ip-item" :class="{ 'ip-item--bad': summarize(b).failed }">
        <button type="button" class="ip-head" :aria-expanded="open.has(b.id)" @click="toggle(b.id)">
          <UiIcon name="chevron" class="ip-chev" :class="{ 'ip-chev--open': open.has(b.id) }" />
          <span class="ip-time">{{ clock(b.time) }}</span>
          <span class="ip-title">{{ summarize(b).title }}</span>
          <span v-if="b.status" class="ip-status">{{ b.status }}</span>
          <span class="ip-ms">{{ Math.round(b.ms) }} ms</span>
          <span class="ip-sum">{{ summaryLine(summarize(b)) }}</span>
        </button>
        <ol v-if="open.has(b.id)" class="ip-events">
          <li v-for="(e, i) in b.events" :key="i" class="ip-ev" :class="`ip-ev--${e.type}`">
            <span class="ip-at">+{{ Math.round(e.at) }} ms</span>
            <span class="ip-kind">{{ label(e) }}</span>
            <div class="ip-body">
              <template v-if="e.type === 'query'">
                <code class="ip-sql">{{ e.sql }}</code>
                <span v-if="e.bindings?.length" class="ip-dim">[{{ e.bindings.map(formatBinding).join(', ') }}]</span>
                <span class="ip-dim">{{ e.ms }} ms<template v-if="e.connection"> · {{ e.connection }}</template></span>
                <span v-if="repeat(b, e)" class="ip-warn">
                  Ran {{ repeat(b, e) }} times in this request: possible N+1. Eager load with with().
                </span>
              </template>
              <template v-else-if="e.type === 'job'">
                <span>{{ e.name }}</span>
                <span class="ip-dim">{{ e.queue }}<template v-if="e.ms != null"> · {{ e.ms }} ms</template></span>
                <span v-if="e.error" class="ip-bad">{{ e.error }}</span>
              </template>
              <template v-else-if="e.type === 'mail'">
                <span>{{ e.subject || '(no subject)' }}</span>
                <span class="ip-dim">to {{ (e.to ?? []).join(', ') }}</span>
              </template>
              <template v-else-if="e.type === 'log'">
                <span :class="{ 'ip-bad': ['error', 'critical', 'alert', 'emergency'].includes(e.level ?? '') }">{{ e.message }}</span>
              </template>
              <template v-else>
                <span class="ip-bad">{{ e.class }}: {{ e.message }}</span>
                <span class="ip-dim ip-mono">{{ e.file }}:{{ e.line }}</span>
              </template>
            </div>
          </li>
          <li v-if="!b.events.length" class="ip-dim">Nothing was recorded for this request.</li>
          <li v-if="b.dropped" class="ip-dim">{{ b.dropped }} more events were not recorded (limit 400 per request).</li>
        </ol>
      </li>
    </ol>
  </div>
</template>

<style scoped>
.ip { display: flex; flex-direction: column; gap: var(--space-2); min-width: 0; }
.ip-tools { display: flex; justify-content: flex-end; }
.ip-empty { margin: 0; color: var(--muted); font-size: var(--text-sm); }
.ip-list, .ip-events { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-2); }
.ip-item { border: 1px solid var(--border); border-radius: var(--radius-xs); background: var(--bg-sunken); min-width: 0; }
.ip-item--bad { border-color: var(--red); }
.ip-head {
  width: 100%;
  display: flex;
  flex-wrap: wrap;
  gap: 4px var(--space-2);
  align-items: baseline;
  padding: 6px 10px;
  border: 0;
  background: none;
  color: var(--text);
  font: inherit;
  font-size: var(--text-xs);
  text-align: left;
  cursor: pointer;
}
.ip-head:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ip-chev { align-self: center; color: var(--muted); transition: transform var(--dur-fast) var(--ease); }
.ip-chev--open { transform: rotate(90deg); }
.ip-time, .ip-ms { color: var(--faint); font-variant-numeric: tabular-nums; }
.ip-title { font-family: var(--font-mono); min-width: 0; overflow-wrap: anywhere; }
.ip-status { font-family: var(--font-mono); color: var(--muted); }
.ip-sum { flex-basis: 100%; padding-left: 22px; color: var(--muted); }
.ip-events { padding: 0 10px 8px; gap: 6px; font-size: var(--text-xs); }
.ip-ev { display: grid; grid-template-columns: 64px 92px minmax(0, 1fr); gap: var(--space-2); align-items: baseline; border-top: 1px solid var(--border); padding-top: 6px; }
.ip-at { color: var(--faint); font-variant-numeric: tabular-nums; }
.ip-kind { color: var(--muted); }
.ip-body { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.ip-sql, .ip-mono { font-family: var(--font-mono); overflow-wrap: anywhere; white-space: pre-wrap; }
.ip-dim { color: var(--faint); overflow-wrap: anywhere; }
.ip-warn { color: var(--amber); }
.ip-bad { color: var(--red); overflow-wrap: anywhere; }
</style>
