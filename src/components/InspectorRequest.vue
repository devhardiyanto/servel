<script setup lang="ts">
// Isi satu request di Inspector: query, view, timeline, dan data request.
import { computed, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import UiButton from '@/components/ui/UiButton.vue'
import { editorSpike, openEditor } from '@/editor/api'
import { useToast } from '@/composables/useToast'
import { projectExplain } from '@/database/projectExplain'
import { useProjectActions } from '@/composables/useProjectActions'
import DumpTree from '@/components/DumpTree.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import type { Dump } from '@/composables/useDumps'
import type { Project } from '@/types/mise'
import {
  axisTicks, eagerLoadHint, formatBinding, markQueries, queryRows, timeline, timelineNote,
  type InspectBatch, type InspectEvent,
} from '@/utils/inspector'

const props = defineProps<{ project: Project; batch: InspectBatch; slowMs: number; replaying: boolean; dumps: Dump[] }>()
const emit = defineEmits<{ replay: []; copyCurl: [] }>()
const toast = useToast()
const actions = useProjectActions()
function explainQuery(event: InspectEvent): void {
  if (!event.sql) return
  projectExplain.value = { projectId: props.project.id, sql: event.sql, bindings: event.bindings ?? [] }
  actions.detailTab.value = 'database'
}

type Tab = 'queries' | 'views' | 'dumps' | 'timeline' | 'request'
const tab = ref<Tab>('queries')

const marks = computed(() => markQueries(props.batch.events, props.slowMs))
const queries = computed(() => props.batch.events.filter((e) => e.type === 'query'))
const views = computed(() => {
  // Satu baris per view: berapa kali dirender, data dari render pertama.
  const map = new Map<string, { e: InspectEvent; times: number }>()
  for (const e of props.batch.events) {
    if (e.type !== 'view' || !e.name) continue
    const v = map.get(e.name)
    if (v) v.times++
    else map.set(e.name, { e, times: 1 })
  }
  return [...map.values()]
})
/** dump() tidak membawa id request: dicocokkan lewat URI dan waktu. */
const ownDumps = computed(() => {
  const r = props.batch.request
  if (!r?.uri) return []
  const end = props.batch.time + props.batch.ms / 1000 + 1
  return props.dumps.filter((d) => d.request?.uri === r.uri && d.time >= Math.floor(props.batch.time) && d.time <= end)
})
const rows = computed(() => queryRows(props.batch.events, marks.value))
const queryMs = computed(() => Math.round(queries.value.reduce((n, e) => n + (e.ms ?? 0), 0)))
const tabs = computed<{ id: Tab; label: string }[]>(() => [
  { id: 'queries', label: `Queries ${queries.value.length}` },
  { id: 'views', label: `Views ${views.value.length}` },
  ...(ownDumps.value.length ? [{ id: 'dumps' as const, label: `Dumps ${ownDumps.value.length}` }] : []),
  { id: 'timeline', label: 'Timeline' },
  { id: 'request', label: 'Request' },
])
const ticks = computed(() => axisTicks(totalMs.value))
const LEGEND = [['PHP', 'var(--muted)'], ['Query', 'var(--violet)'], ['View', 'var(--green)'], ['Mail, job', 'var(--amber)'], ['Exception', 'var(--red)']]
const openView = ref<string | null>(null)
const segments = computed(() => timeline(props.batch))
const totalMs = computed(() => Math.max(1, props.batch.ms))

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

const segColor: Record<string, string> = {
  request: 'var(--accent)', boot: 'var(--muted)', route: 'var(--muted)', query: 'var(--violet)', view: 'var(--green)', mail: 'var(--amber)',
  job: 'var(--amber)', log: 'var(--faint)', exception: 'var(--red)', response: 'var(--muted)',
}
</script>

<template>
  <div class="ip-open">
    <div class="ip-tabs" role="tablist" aria-label="Request details">
      <button v-for="t in tabs" :key="t.id" type="button" role="tab" class="ip-tab" :aria-selected="tab === t.id" @click="tab = t.id">{{ t.label }}</button>
      <span class="ip-sp"></span>
      <template v-if="batch.request?.uri">
        <UiButton size="sm" variant="quiet" @click="emit('copyCurl')">Copy as curl</UiButton>
        <UiButton size="sm" :loading="replaying" @click="emit('replay')">Replay</UiButton>
      </template>
    </div>

    <!-- Queries (NB1) -->
    <ol v-if="tab === 'queries'" class="ip-qs" role="tabpanel">
      <li v-for="(r, i) in rows" :key="i" class="ip-q" :class="{ 'ip-q--flag': r.slow || r.nPlusOne || r.dup }">
        <div class="ip-qhead">
          <span v-if="r.slow" class="ip-chip ip-chip--warn">slow</span>
          <span v-if="r.nPlusOne" class="ip-chip ip-chip--err">N+1 ×{{ r.count }}</span>
          <span v-else-if="r.dup" class="ip-chip ip-chip--warn">dup ×{{ r.count }}</span>
          <code class="ip-sql">{{ r.e.sql }}</code>
          <span class="ip-qms" :class="{ 'ip-warn': r.slow }">{{ r.count > 1 ? `${r.count} × ${Math.round((r.ms / r.count) * 10) / 10} ms` : `${r.e.ms} ms` }}</span>
        </div>
        <span v-if="r.e.bindings?.length && r.count === 1" class="ip-dim ip-mono">[{{ r.e.bindings.map(formatBinding).join(', ') }}]</span>
        <UiBanner v-if="r.nPlusOne && eagerLoadHint(r.e.sql ?? '')" tone="info" title="The same query runs once per row">
          Load it together with the parent: <code class="ip-mono">{{ eagerLoadHint(r.e.sql ?? '') }}</code>
          <template v-if="r.e.file" #actions><UiButton @click="openLine(r.e.file, r.e.line)">Open line</UiButton></template>
        </UiBanner>
        <span v-if="r.e.file || (r.e.sql && project.path && (r.slow || r.nPlusOne))" class="ip-qlinks">
          <button v-if="r.e.file" type="button" class="ip-link" @click="openLine(r.e.file, r.e.line)">{{ r.e.file }}:{{ r.e.line }}</button>
          <button v-if="r.e.sql && project.path && (r.slow || r.nPlusOne)" class="ip-link" type="button" @click="explainQuery(r.e)">Explain</button>
        </span>
      </li>
      <li v-if="!queries.length" class="ip-dim">No queries in this request.</li>
      <li v-else class="ip-total">
        <span class="ip-dim">{{ queries.length }} {{ queries.length === 1 ? 'query' : 'queries' }} · {{ queryMs }} ms in the database</span>
        <UiButton variant="quiet" @click="tab = 'timeline'">Timeline</UiButton>
      </li>
    </ol>

    <div v-else-if="tab === 'dumps'" role="tabpanel" class="ip-qs">
      <div v-for="(d, i) in ownDumps" :key="i" class="ip-q">
        <button v-if="d.file" type="button" class="ip-link" @click="openLine(d.file, d.line ?? undefined)">{{ d.file.split(/[\\/]/).pop() }}:{{ d.line }}</button>
        <ul v-if="d.tree" class="ip-tree" role="tree" aria-label="Dump"><DumpTree :node="d.tree" /></ul>
        <pre v-else class="ip-data">{{ d.text }}</pre>
      </div>
    </div>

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
      <div class="ip-seg ip-axis" aria-hidden="true">
        <span></span><span></span>
        <span class="ip-axis-bar"><span v-for="t in ticks" :key="t" :style="{ left: `${(t / totalMs) * 100}%` }">{{ t }}</span></span>
        <span class="ip-seg-ms">ms</span>
      </div>
      <div v-for="(s, i) in segments" :key="i" class="ip-seg">
        <span class="ip-seg-k">{{ s.label }}</span>
        <span class="ip-seg-d" :title="s.detail">{{ s.detail }}</span>
        <span class="ip-seg-bar" aria-hidden="true">
          <span :style="{ left: `${(s.start / totalMs) * 100}%`, width: `${Math.max(0.6, (s.ms / totalMs) * 100)}%`, background: segColor[s.kind] }"></span>
        </span>
        <span class="ip-seg-ms">{{ s.ms ? `${Math.round(s.ms)} ms` : '' }}</span>
      </div>
      <p class="ip-legend"><span v-for="[name, color] in LEGEND" :key="name"><i :style="{ background: color }"></i>{{ name }}</span></p>
      <p v-if="timelineNote(batch)" class="ip-hint">{{ timelineNote(batch) }}</p>
    </div>

    <!-- Request (NB3, NB4) -->
    <dl v-else class="ip-req" role="tabpanel">
      <template v-if="batch.request?.uri">
        <dt>Method</dt><dd>{{ batch.request.method }}</dd>
        <dt>Path</dt><dd class="ip-mono">{{ batch.request.uri }}</dd>
        <template v-if="batch.request.fields?.length"><dt>Body</dt><dd class="ip-mono">{{ batch.request.fields.join(', ') }}</dd></template>
        <template v-if="batch.request.bodySkipped"><dt>Body</dt><dd>not recorded ({{ batch.request.bodySkipped }}), so Replay is off</dd></template>
        <dt>Headers</dt><dd>{{ Object.keys(batch.request.headers ?? {}).length }}</dd>
        <dt>Cookies</dt><dd class="ip-mono">{{ Object.keys(batch.request.cookies ?? {}).join(', ') || 'none' }}</dd>
      </template>
      <template v-else><dt>Job</dt><dd>{{ batch.request?.job ?? batch.command }}</dd></template>
    </dl>
  </div>
</template>

<style scoped>
.ip-chip { display: inline-flex; align-items: center; height: 22px; flex: none; font-size: var(--text-xs); padding: 0 8px; border-radius: var(--radius-xs); border: 1px solid var(--border); color: var(--muted); white-space: nowrap; }
.ip-chip--warn { color: var(--amber); border-color: color-mix(in srgb, var(--amber) 45%, transparent); background: color-mix(in srgb, var(--amber) 8%, transparent); }
.ip-sp { flex: 1; }
.ip-dim { color: var(--faint); overflow-wrap: anywhere; margin: 0; }
.ip-req { margin: 0; display: grid; grid-template-columns: 80px 1fr; gap: 4px var(--space-2); }
.ip-req dt { color: var(--muted); }
.ip-req dd { margin: 0; }
.ip-open { padding: 0 10px 10px; display: flex; flex-direction: column; gap: var(--space-2); font-size: var(--text-xs); }
.ip-tabs { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; border-bottom: 1px solid var(--border); }
.ip-tab { background: none; border: 0; border-bottom: 2px solid transparent; padding: 6px 8px; color: var(--muted); font: inherit; cursor: pointer; }
.ip-tab[aria-selected='true'] { color: var(--text); border-bottom-color: var(--accent); }
.ip-tab:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ip-qs { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0; }
.ip-q { display: flex; flex-direction: column; gap: 2px; padding: 6px 8px; border-bottom: 1px solid var(--border); }
.ip-q--flag { background: color-mix(in srgb, var(--amber) 6%, transparent); }
.ip-qhead { display: flex; gap: var(--space-2); align-items: baseline; }
.ip-sql, .ip-mono { font-family: var(--font-mono); overflow-wrap: anywhere; white-space: pre-wrap; }
.ip-sql { flex: 1; }
.ip-qms { font-family: var(--font-mono); color: var(--faint); white-space: nowrap; }
.ip-hint { color: var(--amber); }
.ip-hint code { font-family: var(--font-mono); color: var(--text); }
.ip-link { align-self: flex-start; background: none; border: 0; padding: 0; color: var(--accent); font: inherit; cursor: pointer; text-decoration: underline; text-underline-offset: 2px; text-align: left; }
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
.ip-chip--err { color: var(--red); border-color: color-mix(in srgb, var(--red) 45%, transparent); background: color-mix(in srgb, var(--red) 8%, transparent); }
.ip-warn { color: var(--amber); }
.ip-qlinks { display: flex; flex-wrap: wrap; gap: 2px var(--space-4); }
.ip-total { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); }
.ip-tree { margin: 0; padding: 0; font-family: var(--font-mono); max-height: 320px; overflow: auto; }
.ip-axis-bar { position: relative; height: 14px; color: var(--faint); font-family: var(--font-mono); }
.ip-axis-bar span { position: absolute; }
.ip-axis-bar span:last-child:not(:first-child) { transform: translateX(-60%); }
.ip-legend { display: flex; flex-wrap: wrap; gap: 4px var(--space-4); margin: 6px 0 0; color: var(--muted); }
.ip-legend i { display: inline-block; width: 8px; height: 8px; margin-right: 6px; border-radius: 2px; }
</style>
