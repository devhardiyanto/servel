<script setup lang="ts">
// Tab Profile (N-E1 sampai E3): pasang xhprof (Windows, dari PECL), muat
// untuk project ini, rekam satu request, lalu tampilkan tabel fungsi dan
// flame graph. php.ini tidak diubah.
import { computed, ref } from 'vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import ProfileFlame from '@/components/ProfileFlame.vue'
import { useProfileRecorder } from '@/composables/useProfileRecorder'
import { openEditor } from '@/editor/api'
import { openExternal } from '@/utils/openExternal'
import {
  formatUs, relPath, secondsLeft, share, sortFunctions,
  type ProfileFunc, type SortKey,
} from '@/utils/profile'
import type { Project } from '@/types/mise'

const props = defineProps<{ project: Project; running: boolean; armRequest: boolean }>()
const emit = defineEmits<{ restart: []; armHandled: []; inspector: [] }>()
const {
  status, error, installing, installError, installNote, arming, pathFilter, skipAssets,
  profile, selectedRun, loadingRun, now, waiting, timedOut, ready, missing, changedWhileRunning,
  load, openRun, install, toggleOn, arm, cancel, discard,
} = useProfileRecorder(props, () => emit('armHandled'))

const PECL_PAGE = 'https://pecl.php.net/package/xhprof'

const view = ref<'table' | 'flame'>('table')
const views = [
  { value: 'table', label: 'Functions' },
  { value: 'flame', label: 'Flame graph' },
]
const sortKey = ref<SortKey>('incl')
const query = ref('')
const ownOnly = ref(false)

async function openPage(): Promise<void> {
  const path = (status.value?.armed?.path || pathFilter.value || '/').replace(/\*+$/, '')
  await openExternal(`http://localhost:${props.project.port}${path.startsWith('/') ? path : `/${path}`}`)
}

async function openFunc(f: ProfileFunc): Promise<void> {
  if (!f.file) return
  try {
    await openEditor(props.project.path, f.file, f.line)
  } catch (e) {
    error.value = String(e)
  }
}

const rows = computed(() => (profile.value ? sortFunctions(profile.value.functions, sortKey.value, query.value, ownOnly.value) : []))
const selectedName = ref('')
const steps = computed(() => {
  const waitingNow = !!status.value?.armed || waiting.value
  return [
    { label: `xhprof is installed${status.value?.xhprofVersion ? ` (${status.value.xhprofVersion})` : ''}`, state: 'done' },
    { label: waitingNow ? 'Waiting for the next request' : 'Record the next request', state: 'now' },
    { label: 'See where the time went', state: 'todo' },
  ]
})
/** Relasi Eloquent yang dimuat per baris terlihat sebagai getResults yang dipanggil berulang. */
const relationHint = computed(() => {
  const f = profile.value?.functions.find((x) => x.calls >= 5 && /Eloquent\\Relations\\\w+::getResults$/.test(x.name))
  return f ? { name: f.name.split('\\').pop() ?? f.name, calls: f.calls } : null
})
const runOptions = computed(() => (status.value?.runs ?? []).map((r) => ({ value: r.id, label: `${clock(r.time)} · ${r.method} ${r.uri}` })))

function clock(t: number): string {
  return new Date(t * 1000).toLocaleTimeString([], { hour12: false, hour: '2-digit', minute: '2-digit' })
}
function ariaSort(k: SortKey): 'descending' | 'ascending' | 'none' {
  if (sortKey.value !== k) return 'none'
  return k === 'name' ? 'ascending' : 'descending'
}
function onFlameSelect(name: string): void {
  selectedName.value = name
}
const selectedFunc = computed(() => profile.value?.functions.find((f) => f.name === selectedName.value) ?? null)
const xhprofText = computed(() => {
  const s = status.value
  if (!s) return ''
  const php = s.phpVersion ? `PHP ${s.phpVersion}${s.build ? ` (${s.build.split(', ').slice(1).join(', ')})` : ''}` : 'PHP'
  if (s.xhprof === 'loaded') return `${s.xhprofVersion ? `xhprof ${s.xhprofVersion}` : 'xhprof'} is loaded by php.ini for ${php}. Kova adds only its recorder.`
  return `xhprof is installed for ${php}. Kova loads it for this project only; php.ini does not change.`
})
</script>

<template>
  <div class="pp">
    <p v-if="!status && !error" class="pp-dim" role="status">Checking PHP…</p>
    <UiBanner v-else-if="status?.unsupported" tone="info" title="Profile is not available for this project">{{ status.unsupported }}</UiBanner>

    <template v-else-if="status">
      <!-- N-E3: belum terpasang, memasang, gagal -->
      <template v-if="missing">
        <div v-if="installing" class="pp-card" role="status" aria-live="polite">
          <p class="pp-strong"><span class="pp-spin" aria-hidden="true"></span>Downloading xhprof for PHP {{ status.phpVersion }}<template v-if="status.build"> ({{ status.build }})</template></p>
          <p class="pp-dim">From downloads.php.net, the same PECL source Kova uses for other extensions. php.ini does not change.</p>
        </div>
        <UiBanner v-else-if="installError" tone="err" title="xhprof was not installed">
          {{ installError }}
          <div class="pp-row pp-row--top">
            <UiButton @click="install">Try again</UiButton>
            <UiButton variant="quiet" @click="openExternal(PECL_PAGE)">Open PECL page</UiButton>
          </div>
        </UiBanner>
        <EmptyState v-else title="Profiling needs the xhprof extension" icon="layers">
          <template v-if="status.canInstall">
            Kova downloads xhprof for PHP {{ status.phpVersion ?? '' }} from PECL and loads it only for this project's dev server. Requests run normally until you record one.
          </template>
          <template v-else>
            Kova downloads xhprof on Windows only. Here, install it with <code>pecl install xhprof</code> for PHP {{ status.phpVersion ?? '' }}, then check again.
          </template>
          <template #actions>
            <UiButton v-if="status.canInstall" variant="accent" :disabled="!status.phpVersion" @click="install">Install xhprof</UiButton>
            <UiButton v-else @click="load()">Check again</UiButton>
          </template>
        </EmptyState>
        <p v-if="status.error" class="pp-err" role="alert">{{ status.error }}</p>
      </template>

      <template v-else>
        <p v-if="installNote" class="pp-ok" role="status">{{ installNote }}</p>
        <section v-if="status.runs.length" class="pp-result" aria-label="Recorded request">
          <div class="pp-row">
            <UiInput
              v-if="runOptions.length > 1"
              :model-value="selectedRun"
              as="select"
              :options="runOptions"
              aria-label="Recording"
              width="320px"
              @update:model-value="openRun"
            />
            <span class="pp-sp"></span>
            <UiButton v-if="ready && !status.armed" :loading="arming" @click="arm">Record again</UiButton>
            <UiButton variant="quiet" :disabled="!selectedRun" @click="discard">Discard</UiButton>
          </div>
          <p v-if="loadingRun" class="pp-dim" role="status">Reading the recording…</p>
          <template v-else-if="profile">
            <p class="pp-head">
              <span class="pp-mono">{{ profile.method }} {{ profile.uri }}</span>
              <span class="pp-dim">
                recorded {{ clock(profile.time) }} · {{ Math.round(profile.ms) }} ms while recording · {{ profile.calls.toLocaleString() }} function calls<template v-if="profile.status"> · {{ profile.status }}</template>
              </span>
            </p>
            <EmptyState v-if="!profile.functions.length" title="This recording is empty" icon="search">
              xhprof saw no function calls in this request. The page may have been served as a static file, or the request ended before PHP ran.
            </EmptyState>
            <template v-else>
              <div class="pp-row">
                <UiSegmented v-model="view" :options="views" label="Show" />
                <template v-if="view === 'table'">
                  <UiInput v-model="query" type="search" aria-label="Search functions" placeholder="Search functions" width="220px" />
                  <span class="pp-own"><UiToggle size="sm" label="Only this project's code" :on="ownOnly" @click="ownOnly = !ownOnly" /><span class="pp-small">Only this project's code</span></span>
                </template>
              </div>
              <UiBanner v-if="relationHint" tone="info" :title="`${relationHint.name} ran ${relationHint.calls} times`">
                A relation was loaded once per row. Requests shows which query repeats.
                <template #actions><UiButton @click="emit('inspector')">Show in Inspector</UiButton></template>
              </UiBanner>
              <div v-if="view === 'table'" class="pp-table-wrap">
                <table class="pp-table">
                  <caption class="pp-sr">Functions in {{ profile.method }} {{ profile.uri }}, sorted by {{ sortKey }}</caption>
                  <thead>
                    <tr>
                      <th scope="col" :aria-sort="ariaSort('name')"><button type="button" class="pp-sort" @click="sortKey = 'name'">Function</button></th>
                      <th scope="col" class="pp-num" :aria-sort="ariaSort('calls')"><button type="button" class="pp-sort" @click="sortKey = 'calls'">Calls</button></th>
                      <th scope="col" class="pp-num" :aria-sort="ariaSort('incl')"><button type="button" class="pp-sort" @click="sortKey = 'incl'">Inclusive</button></th>
                      <th scope="col">Share</th>
                      <th scope="col" class="pp-num" :aria-sort="ariaSort('excl')"><button type="button" class="pp-sort" @click="sortKey = 'excl'">Exclusive</button></th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr v-for="f in rows" :key="f.name" :class="{ 'pp-mine': f.own }">
                      <td class="pp-fn">
                        <button
                          v-if="f.file"
                          type="button"
                          class="pp-link"
                          :title="`${relPath(f.file, project.path)}${f.line ? `:${f.line}` : ''}`"
                          :aria-label="`Open ${f.name} in Kova Editor`"
                          @click="openFunc(f)"
                        >{{ f.name }}</button>
                        <span v-else>{{ f.name }}</span>
                      </td>
                      <td class="pp-num">{{ f.calls.toLocaleString() }}</td>
                      <td class="pp-num">{{ formatUs(f.incl) }}</td>
                      <td>
                        <span class="pp-bar" role="img" :aria-label="`${share(f.incl, profile.total)} percent`"><span :style="{ width: `${share(f.incl, profile.total)}%` }"></span></span>
                      </td>
                      <td class="pp-num">{{ formatUs(f.excl) }}</td>
                    </tr>
                    <tr v-if="!rows.length"><td colspan="5" class="pp-dim">No function matches.</td></tr>
                  </tbody>
                </table>
                <p v-if="profile.functionCount > profile.functions.length" class="pp-dim">
                  Showing the {{ profile.functions.length }} slowest of {{ profile.functionCount }} functions.
                </p>
              </div>
              <template v-else>
                <ProfileFlame :profile="profile" @select="onFlameSelect" />
                <p v-if="selectedFunc" class="pp-row pp-small" aria-live="polite">
                  <span class="pp-mono">{{ selectedFunc.name }}</span>
                  <span class="pp-dim">{{ selectedFunc.calls }} calls · {{ formatUs(selectedFunc.incl) }} inclusive · {{ formatUs(selectedFunc.excl) }} exclusive</span>
                  <UiButton v-if="selectedFunc.file" size="sm" @click="openFunc(selectedFunc)">Open in Kova Editor</UiButton>
                </p>
              </template>
              <p class="pp-dim">Times include profiler overhead. Use them to rank functions, not as the page's real speed.</p>
            </template>
          </template>
        </section>
        <ol v-else class="pp-steps" aria-label="How to record a request">
          <li v-for="(st, n) in steps" :key="st.label" :class="`pp-step pp-step--${st.state}`"><span class="pp-n" aria-hidden="true">{{ n + 1 }}</span><span>{{ st.label }}<span class="sr-only">{{ st.state === 'done' ? ', done' : st.state === 'now' ? ', current step' : '' }}</span></span></li>
        </ol>
        <div class="pp-row">
          <UiToggle size="sm" label="Load xhprof for this project" :on="!!project.profiler" @click="toggleOn" />
          <span>Load xhprof for this project</span>
          <span v-if="changedWhileRunning || (project.profiler && running && !status.active)" class="pp-hint">
            Restart {{ project.name }} to load it.
            <UiButton size="sm" variant="quiet" @click="emit('restart')">Restart</UiButton>
          </span>
        </div>
        <p class="pp-dim">{{ xhprofText }}</p>
        <p v-if="project.profiler && !running" class="pp-dim">Start {{ project.name }} to record a request.</p>

        <!-- N-E1: rekam request berikutnya -->
        <div v-if="status.armed" class="pp-card pp-card--armed" role="status" aria-live="polite">
          <p class="pp-strong"><span class="pp-dot" aria-hidden="true"></span>Recording armed for the next request</p>
          <p class="pp-dim">
            Open or reload a page of {{ project.name }}<template v-if="status.armed.path"> under <code>{{ status.armed.path }}</code></template>.
            Kova records that one request, then turns recording off. {{ secondsLeft(status.armed, now) }} s left.
          </p>
          <div class="pp-row">
            <UiButton variant="accent" @click="openPage">Open localhost:{{ project.port }}{{ status.armed.path.replace(/\*+$/, '') }}</UiButton>
            <UiButton @click="cancel">Cancel recording</UiButton>
          </div>
        </div>
        <div v-if="ready || status.armed" class="pp-form">
          <UiInput v-model="pathFilter" label="Only requests to" placeholder="/invoices" help="Leave empty for any page." mono :disabled="!!status.armed" width="220px" />
          <div class="pp-row">
            <UiToggle size="sm" label="Skip assets and Vite requests" :on="skipAssets" :disabled="!!status.armed" @click="skipAssets = !skipAssets" />
            <span>Skip assets and Vite requests</span>
          </div>
          <div v-if="!status.armed" class="pp-row">
            <UiButton variant="accent" size="md" :loading="arming" @click="arm">{{ status.runs.length ? 'Record again' : 'Record next request' }}</UiButton>
          </div>
          <UiBanner v-if="!status.runs.length" tone="warn" title="The recorded request runs slower than normal">Compare functions with each other, not with timings from Inspector.</UiBanner>
        </div>
        <p v-if="waiting && !status.armed" class="pp-dim" role="status">Recording a request. The result shows up here when it finishes.</p>
        <UiBanner v-if="timedOut != null && !status.armed" tone="warn" title="Recording timed out">
          No request matched {{ timedOut || 'any page' }} in 5 minutes. Recording is off again.
        </UiBanner>

        <!-- N-E2: hasil -->
      </template>
    </template>
    <p v-if="error" class="pp-err" role="alert">{{ error }}</p>
  </div>
</template>

<style scoped>
.pp { display: flex; flex-direction: column; gap: var(--space-3); min-width: 0; }
.pp-row { display: flex; gap: var(--space-2); align-items: center; flex-wrap: wrap; font-size: var(--text-sm); }
.pp-row--top { margin-top: var(--space-2); }
.pp-form { display: flex; flex-direction: column; gap: var(--space-2); }
.pp-card { border: 1px solid var(--border); border-radius: var(--radius-xs); background: var(--bg-sunken); padding: 10px 12px; display: flex; flex-direction: column; gap: 6px; }
.pp-card--armed { border-color: var(--accent); }
.pp-strong { margin: 0; font-weight: 500; display: flex; gap: var(--space-2); align-items: center; }
.pp-dim { margin: 0; color: var(--faint); font-size: var(--text-xs); }
.pp-own { display: inline-flex; align-items: center; gap: var(--space-2); white-space: nowrap; }
.pp-small { font-size: var(--text-xs); color: var(--muted); }
.pp-hint { color: var(--amber); font-size: var(--text-xs); display: inline-flex; gap: var(--space-1); align-items: center; }
.pp-ok { margin: 0; color: var(--green); font-size: var(--text-xs); }
.pp-err { margin: 0; color: var(--red); font-size: var(--text-xs); }
.pp-dim code, .pp code { font-family: var(--font-mono); font-size: var(--text-xs); }
.pp-dot { width: 8px; height: 8px; border-radius: 50%; background: var(--red); animation: pp-pulse 1.2s ease-in-out infinite; }
.pp-spin { width: 12px; height: 12px; border-radius: 50%; border: 2px solid var(--border-strong); border-top-color: var(--accent); animation: pp-rot 0.8s linear infinite; }
@keyframes pp-pulse { 50% { opacity: 0.35; } }
@keyframes pp-rot { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .pp-dot, .pp-spin { animation: none; } }
.pp-result { display: flex; flex-direction: column; gap: var(--space-2); min-width: 0; }
.pp-head { margin: 0; display: flex; flex-wrap: wrap; gap: 4px var(--space-2); align-items: baseline; }
.pp-mono { font-family: var(--font-mono); font-size: var(--text-xs); overflow-wrap: anywhere; }
.pp-table-wrap { overflow-x: auto; }
.pp-table { width: 100%; border-collapse: collapse; font-size: var(--text-xs); }
.pp-table th, .pp-table td { padding: 5px 8px; border-bottom: 1px solid var(--border); text-align: left; vertical-align: middle; }
.pp-table th { color: var(--muted); font-weight: 500; white-space: nowrap; }
.pp-num { text-align: right !important; font-variant-numeric: tabular-nums; white-space: nowrap; }
.pp-sort { border: 0; background: none; padding: 0; color: inherit; font: inherit; cursor: pointer; }
.pp-sort:hover { color: var(--text); }
.pp-sort:focus-visible, .pp-link:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
th[aria-sort='descending'] .pp-sort::after { content: ' ↓'; }
th[aria-sort='ascending'] .pp-sort::after { content: ' ↑'; }
.pp-fn { font-family: var(--font-mono); overflow-wrap: anywhere; min-width: 150px; }
.pp-mine .pp-fn { font-weight: 600; }
.pp-link { border: 0; background: none; padding: 0; color: var(--accent); font: inherit; text-align: left; cursor: pointer; overflow-wrap: anywhere; }
.pp-link:hover { text-decoration: underline; }
.pp-bar { display: block; width: 72px; height: 8px; border-radius: 2px; background: var(--surface3, var(--border)); overflow: hidden; }
.pp-bar span { display: block; height: 100%; background: var(--accent); }
.pp-sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
.pp-sp { flex: 1; }
.pp-steps { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-2); font-size: var(--text-sm); }
.pp-step { display: flex; align-items: center; gap: var(--space-2); }
.pp-step--todo { color: var(--muted); }
.pp-n { width: 22px; height: 22px; flex: none; display: grid; place-items: center; border: 1px solid var(--border-strong); border-radius: 50%; font-size: var(--text-xs); }
.pp-step--done .pp-n { border-color: transparent; background: color-mix(in srgb, var(--green) 20%, transparent); color: var(--green); }
.pp-step--now .pp-n { border-color: transparent; background: var(--accent); color: var(--accent-ink); }
</style>
