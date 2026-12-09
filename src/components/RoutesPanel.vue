<script setup lang="ts">
// Tab Routes (BA N-D3): hasil `php artisan route:list --json` sebagai tabel
// dengan filter method, teks dan middleware. Backend menyimpan hasilnya
// sampai routes/*.php atau composer.lock berubah; Refresh menjalankan ulang.
import { computed, reactive, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import ArtisanFailure from '@/components/ArtisanFailure.vue'
import { openEditor } from '@/editor/api'
import { openExternal } from '@/utils/openExternal'
import { useToast } from '@/composables/useToast'
import {
  clock, fillUri, filterRoutes, hasController, isGet, middlewareList, routeUrl, shortAction, uriParams,
  type MethodFilter, type Route, type RoutesResult,
} from '@/utils/laravelTools'
import type { Project } from '@/types/mise'

const props = defineProps<{ project: Project }>()
const emit = defineEmits<{ laravelLog: [] }>()
const toast = useToast()

const result = ref<RoutesResult | null>(null)
const loading = ref(false)
const error = ref('')
const method = ref<MethodFilter>('all')
const methods = [
  { value: 'all', label: 'All' },
  { value: 'GET', label: 'GET' },
  { value: 'POST', label: 'POST' },
  { value: 'PUT', label: 'PUT/PATCH' },
  { value: 'DELETE', label: 'DELETE' },
]
const text = ref('')
const middleware = ref('')
const hidePackages = ref(true)
const selected = ref<Route | null>(null)
const params = reactive<Record<string, string>>({})
const source = ref<{ path: string; line: number | null; found: boolean } | null>(null)
const sourceError = ref('')

async function load(refresh = false): Promise<void> {
  loading.value = true
  error.value = ''
  try {
    result.value = await invoke<RoutesResult>('laravel_routes', { projectId: props.project.id, refresh })
    if (selected.value) {
      const s = selected.value
      selected.value = result.value.routes.find((r) => r.uri === s.uri && r.methods.join() === s.methods.join()) ?? null
    }
  } catch (e) {
    error.value = String(e)
  } finally {
    loading.value = false
  }
}

watch(() => [props.project.id, props.project.path], () => {
  result.value = null
  selected.value = null
  void load()
}, { immediate: true })

const all = computed(() => result.value?.routes ?? [])
const rows = computed(() => filterRoutes(all.value, { method: method.value, text: text.value, middleware: middleware.value, hidePackages: hidePackages.value }))
const middlewareOptions = computed(() => [{ value: '', label: 'Any middleware' }, ...middlewareList(all.value).map((m) => ({ value: m, label: m }))])
const packageCount = computed(() => all.value.filter((r) => r.package).length)

const countText = computed(() => {
  const q = text.value.trim()
  const base = `${rows.value.length} of ${all.value.length} routes`
  return q ? `${base} match "${q}"` : rows.value.length === all.value.length ? `${all.value.length} routes` : `${base} shown`
})

function rowKey(r: Route): string {
  return `${r.methods.join('|')} ${r.domain ?? ''}${r.uri}`
}

async function select(r: Route): Promise<void> {
  if (selected.value && rowKey(selected.value) === rowKey(r)) {
    selected.value = null
    return
  }
  selected.value = r
  for (const k of Object.keys(params)) delete params[k]
  source.value = null
  sourceError.value = ''
  if (!hasController(r.action)) return
  try {
    source.value = await invoke('laravel_route_source', { projectId: props.project.id, action: r.action })
  } catch (e) {
    sourceError.value = String(e)
  }
}

function relPath(p: string): string {
  const base = props.project.path.replace(/\\/g, '/').replace(/\/$/, '')
  const f = p.replace(/\\/g, '/')
  return f.toLowerCase().startsWith(base.toLowerCase() + '/') ? f.slice(base.length + 1) : f
}

async function openController(): Promise<void> {
  if (!source.value) return
  try {
    await openEditor(props.project.path, source.value.path, source.value.line)
  } catch (e) {
    toast.error(`Could not open the controller: ${String(e)}`)
  }
}

const selectedParams = computed(() => (selected.value ? uriParams(selected.value.uri) : []))
const filledUri = computed(() => (selected.value ? fillUri(selected.value.uri, params) : null))
const selectedUrl = computed(() => (selected.value && filledUri.value != null ? routeUrl(filledUri.value, props.project.port ?? 80, selected.value.domain) : null))

async function openUrl(): Promise<void> {
  if (selectedUrl.value) await openExternal(selectedUrl.value)
}
async function copyUrl(): Promise<void> {
  if (!selectedUrl.value) return
  try {
    await navigator.clipboard.writeText(selectedUrl.value)
    toast.show('Copied the URL.')
  } catch (e) {
    toast.error(`Could not copy: ${String(e)}`)
  }
}

function methodClass(m: string): string {
  return `rp-m rp-m--${m.toLowerCase()}`
}
</script>

<template>
  <div class="rp">
    <UiBanner v-if="result?.unsupported" tone="info" title="Routes are not available for this project">{{ result.unsupported }}</UiBanner>

    <!-- N-D5: memuat (pertama kali atau Refresh tanpa hasil sebelumnya) -->
    <div v-else-if="loading && !result?.routes.length" class="rp-card" role="status" aria-live="polite">
      <p class="rp-strong"><span class="rp-spin" aria-hidden="true"></span>Running php artisan route:list --json in {{ project.name }}</p>
      <p class="rp-dim">Kova keeps the list until a file in routes/ or composer.lock changes.</p>
    </div>

    <ArtisanFailure v-else-if="result?.failure" :failure="result.failure" :folder="project.path" :busy="loading" @retry="load(true)" @laravel-log="emit('laravelLog')" />

    <template v-else-if="result">
      <div class="rp-tools">
        <UiSegmented v-model="method" :options="methods" label="Method" />
        <UiInput v-model="text" type="search" aria-label="Filter routes by URI, name or action" placeholder="URI, name or action" width="220px" />
        <UiInput v-model="middleware" as="select" :options="middlewareOptions" aria-label="Middleware" width="170px" />
        <span class="rp-check">
          <UiToggle size="sm" label="Hide package routes" :on="hidePackages" @click="hidePackages = !hidePackages" />
          <span>Hide package routes<template v-if="packageCount"> ({{ packageCount }})</template></span>
        </span>
        <UiButton variant="quiet" :loading="loading" @click="load(true)">Refresh</UiButton>
      </div>

      <EmptyState v-if="!all.length" title="No routes" icon="lines">
        route:list found no routes in this project. Add one in routes/web.php, then refresh.
      </EmptyState>
      <div v-else class="rp-wrap">
        <table class="rp-table">
          <caption class="rp-sr">Routes of {{ project.name }}. {{ countText }}</caption>
          <thead>
            <tr>
              <th scope="col">Method</th>
              <th scope="col">URI</th>
              <th scope="col">Name</th>
              <th scope="col">Action</th>
              <th scope="col">Middleware</th>
            </tr>
          </thead>
          <tbody>
            <template v-for="r in rows" :key="rowKey(r)">
              <tr :class="{ 'rp-sel': selected && rowKey(selected) === rowKey(r), 'rp-pkg': r.package }">
                <td class="rp-methods"><span v-for="m in r.methods" :key="m" :class="methodClass(m)">{{ m }}</span></td>
                <td class="rp-uri">
                  <button
                    type="button"
                    class="rp-link"
                    :aria-expanded="!!selected && rowKey(selected) === rowKey(r)"
                    :aria-label="`${r.methods.join(' ')} ${r.uri}, show actions`"
                    @click="select(r)"
                  ><template v-if="r.domain">{{ r.domain }}</template>{{ r.uri }}</button>
                </td>
                <td class="rp-mono rp-faint">{{ r.name ?? '' }}</td>
                <td class="rp-mono">{{ shortAction(r.action) }}</td>
                <td class="rp-mono rp-faint">{{ r.middleware.join(', ') }}</td>
              </tr>
              <tr v-if="selected && rowKey(selected) === rowKey(r)" class="rp-detail">
                <td colspan="5">
                  <div class="rp-detail-body">
                    <p v-if="source" class="rp-dim">
                      <code>{{ relPath(source.path) }}<template v-if="source.line">:{{ source.line }}</template></code>
                      <template v-if="!source.found"> · the method is not in this file (a trait or parent class); Kova opens the class.</template>
                    </p>
                    <p v-else-if="sourceError" class="rp-dim">{{ sourceError }}</p>
                    <p v-else-if="!hasController(r.action)" class="rp-dim">This route is a closure in a routes file.</p>
                    <div v-if="isGet(r) && selectedParams.length" class="rp-params">
                      <UiInput
                        v-for="name in selectedParams"
                        :key="name"
                        v-model="params[name]"
                        :label="name.replace(/\?$/, '') + (name.endsWith('?') ? ' (optional)' : '')"
                        :placeholder="name.endsWith('?') ? '' : '1'"
                        mono
                        width="140px"
                      />
                    </div>
                    <div class="rp-row">
                      <UiButton v-if="hasController(r.action)" variant="accent" :disabled="!source" @click="openController">Open controller</UiButton>
                      <template v-if="isGet(r)">
                        <UiButton :disabled="!selectedUrl" @click="openUrl">Open {{ filledUri ?? r.uri }}</UiButton>
                        <UiButton variant="quiet" :disabled="!selectedUrl" @click="copyUrl">Copy URL</UiButton>
                        <span v-if="!selectedUrl" class="rp-dim">Fill in the parameters to open this URL.</span>
                      </template>
                    </div>
                  </div>
                </td>
              </tr>
            </template>
            <tr v-if="!rows.length"><td colspan="5" class="rp-dim">No route matches these filters.</td></tr>
          </tbody>
        </table>
      </div>
      <p class="rp-foot" aria-live="polite">
        <span>{{ countText }}</span>
        <span class="rp-dim">From php artisan route:list --json · {{ clock(result.loadedAt) }}<template v-if="result.cached"> (unchanged since)</template></span>
      </p>
    </template>
    <p v-if="error" class="rp-err" role="alert">{{ error }}</p>
  </div>
</template>

<style scoped>
.rp { display: flex; flex-direction: column; gap: var(--space-3); min-width: 0; }
.rp-tools { display: flex; gap: var(--space-2); align-items: center; flex-wrap: wrap; }
.rp-check { display: inline-flex; gap: var(--space-2); align-items: center; font-size: var(--text-sm); }
.rp-card { border: 1px solid var(--border); border-radius: var(--radius-xs); background: var(--bg-sunken); padding: 10px 12px; display: flex; flex-direction: column; gap: 6px; }
.rp-strong { margin: 0; font-weight: 500; display: flex; gap: var(--space-2); align-items: center; }
.rp-dim { margin: 0; color: var(--faint); font-size: var(--text-xs); }
.rp-dim code { font-family: var(--font-mono); }
.rp-err { margin: 0; color: var(--red); font-size: var(--text-xs); }
.rp-spin { width: 12px; height: 12px; border-radius: 50%; border: 2px solid var(--border-strong); border-top-color: var(--accent); animation: rp-rot 0.8s linear infinite; }
@keyframes rp-rot { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .rp-spin { animation: none; } }
.rp-wrap { overflow-x: auto; }
.rp-table { width: 100%; border-collapse: collapse; font-size: var(--text-xs); }
.rp-table th, .rp-table td { padding: 5px 8px; border-bottom: 1px solid var(--border); text-align: left; vertical-align: middle; }
.rp-table th { color: var(--muted); font-weight: 500; white-space: nowrap; }
.rp-mono { font-family: var(--font-mono); overflow-wrap: anywhere; }
.rp-faint { color: var(--muted); }
.rp-methods { white-space: nowrap; }
.rp-m { display: inline-block; font-family: var(--font-mono); font-size: 10px; font-weight: 600; padding: 1px 5px; border-radius: 3px; margin-right: 3px; background: var(--surface2, var(--bg-sunken)); color: var(--text); }
.rp-m--get { color: var(--green); }
.rp-m--post { color: var(--accent); }
.rp-m--put, .rp-m--patch { color: var(--amber); }
.rp-m--delete { color: var(--red); }
.rp-uri { font-family: var(--font-mono); min-width: 160px; }
.rp-link { border: 0; background: none; padding: 0; color: var(--text); font: inherit; text-align: left; cursor: pointer; overflow-wrap: anywhere; }
.rp-link:hover { color: var(--accent); text-decoration: underline; }
.rp-link:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
.rp-sel > td { background: var(--bg-sunken); }
.rp-pkg .rp-uri { color: var(--muted); }
.rp-detail > td { background: var(--bg-sunken); }
.rp-detail-body { display: flex; flex-direction: column; gap: var(--space-2); padding: 4px 0; }
.rp-params { display: flex; gap: var(--space-2); flex-wrap: wrap; }
.rp-row { display: flex; gap: var(--space-2); align-items: center; flex-wrap: wrap; }
.rp-foot { margin: 0; display: flex; gap: var(--space-3); flex-wrap: wrap; font-size: var(--text-xs); }
.rp-sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
</style>
