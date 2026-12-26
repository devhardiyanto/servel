<script setup lang="ts">
// Isi satu request di Inspector: query, view, timeline, dan data request.
import { computed, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import UiButton from '@/components/ui/UiButton.vue'
import { editorSpike, openEditor } from '@/editor/api'
import { useToast } from '@/composables/useToast'
import { projectExplain } from '@/database/projectExplain'
import { useProjectActions } from '@/composables/useProjectActions'
import type { Project } from '@/types/mise'
import {
  eagerLoadHint, formatBinding, markQueries, queryMark, timeline, timelineNote,
  type InspectBatch, type InspectEvent,
} from '@/utils/inspector'

const props = defineProps<{ project: Project; batch: InspectBatch; slowMs: number; replaying: boolean }>()
const emit = defineEmits<{ replay: []; copyCurl: [] }>()
const toast = useToast()
const actions = useProjectActions()
function explainQuery(event: InspectEvent): void {
  if (!event.sql) return
  projectExplain.value = { projectId: props.project.id, sql: event.sql, bindings: event.bindings ?? [] }
  actions.detailTab.value = 'database'
}

type Tab = 'queries' | 'views' | 'timeline' | 'request'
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
  boot: 'var(--muted)', route: 'var(--muted)', query: 'var(--accent)', view: 'var(--green)', mail: 'var(--amber)',
  job: 'var(--amber)', log: 'var(--faint)', exception: 'var(--red)', response: 'var(--muted)',
}
</script>

<template>
  <div class="ip-open">
    <div class="ip-tabs" role="tablist" aria-label="Request details">
      <button v-for="t in (['queries', 'views', 'timeline', 'request'] as Tab[])" :key="t" type="button" role="tab" class="ip-tab" :aria-selected="tab === t" @click="tab = t">
        {{ t === 'queries' ? `Queries ${queries.length}` : t === 'views' ? `Views ${views.length}` : t === 'timeline' ? 'Timeline' : 'Request' }}
      </button>
      <span class="ip-sp"></span>
      <template v-if="batch.request?.uri">
        <UiButton size="sm" variant="quiet" @click="emit('copyCurl')">Copy as curl</UiButton>
        <UiButton size="sm" :loading="replaying" @click="emit('replay')">Replay</UiButton>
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
.ip-chip { font-size: 11px; padding: 1px 6px; border-radius: 999px; border: 1px solid var(--border); color: var(--muted); }
.ip-chip--warn { color: var(--amber); border-color: color-mix(in srgb, var(--amber) 50%, transparent); }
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
</style>
