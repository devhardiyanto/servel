<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { asDbError, dbEnvGuess, dbEnvPreview, dbEnvProjects, dbEnvSave, dbEnvSources, dbEnvTest,
  type Connection, type ConnectionInput, type TestResult, type DbKind, type EnvField, type EnvKeys, type EnvLine, type EnvLink, type EnvProject, type EnvSource } from '../api'
import { blankInput, COLORS, colorCss, DB_TYPES, groupNames } from '../connections'
import { lineRange, mappedKeys, previewValue, remoteMapping, selectedLines } from '../envLink'
import { db } from '../store'
import TestSteps from './TestSteps.vue'
import Modal from './Modal.vue'

const props = defineProps<{ projectId?: string; existing?: Connection }>()
const emit = defineEmits<{ close: []; saved: [connection: Connection] }>()
const existing = props.existing?.link
const projects = ref<EnvProject[]>([])
const projectId = ref(existing?.projectId ?? props.projectId ?? '')
const project = computed(() => projects.value.find(item => item.id === projectId.value))
const sources = ref<EnvSource[]>([])
const source = ref<EnvSource>()
const lines = ref<EnvLine[]>([])
const loading = ref(true)
const busy = ref<'guess' | 'test' | 'save' | null>(null)
const error = ref('')
const success = ref('')
const step = ref<1 | 2>(1)
const list = ref<HTMLElement>()
const mapping = ref<HTMLElement>()
watch(step, async value => {
  await nextTick()
  if (value === 2) mapping.value?.querySelector<HTMLElement>('button[aria-pressed=true]')?.focus()
  else list.value?.querySelector<HTMLElement>('[tabindex="0"]')?.focus()
})
const anchor = ref(0)
const cursor = ref(0)
const range = computed(() => lineRange(anchor.value, cursor.value))
const selected = computed(() => selectedLines(lines.value, range.value))
const used = computed(() => [...new Set(selected.value.map(row => row.usedBy).filter(Boolean))])
const fields: Record<EnvField, string> = { url: 'URL', host: 'Host', port: 'Port', database: 'Database', user: 'User', password: 'Password' }
const keys = ref<EnvKeys>({})
const kind = ref<DbKind>('mysql')
const name = ref('')
const color = ref<string | null>(null)
const group = ref('')
const production = ref(false)
const tls = ref<Connection['tls']>('prefer')
const redisTls = ref<'prefer' | 'require'>('prefer')
const result = ref<TestResult>()
const sqlServer = computed(() => ['mysql', 'mariadb', 'postgres'].includes(kind.value))

function remap(field: EnvField) {
  if (field !== 'host' && field !== 'url') return
  if (kind.value !== 'sqlite') production.value = !!props.existing?.production || remoteMapping(keys.value, selected.value)
}
const title = computed(() => props.existing ? 'Edit keys for ' + props.existing.name : project.value ? 'Add connection from ' + project.value.name + ' env' : 'Add connection from env')
let revision = 0
let initialized = false

function move(line: number, extend: boolean, focus = false): void {
  if (!extend) anchor.value = line
  else if (!anchor.value) anchor.value = lines.value[0]?.line ?? line
  cursor.value = line
  if (focus) void nextTick(() => list.value?.querySelector<HTMLElement>('[tabindex="0"]')?.focus())
}

function onKey(e: KeyboardEvent, i: number): void {
  const index = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: lines.value.length - 1 }[e.key]
  if (index === undefined) return
  e.preventDefault()
  move(lines.value[Math.max(0, Math.min(index, lines.value.length - 1))].line, e.shiftKey, true)
}

async function preview(item: EnvSource): Promise<void> {
  const token = ++revision
  source.value = item
  lines.value = []
  loading.value = true
  error.value = ''
  initialized = false
  try {
    const result = await dbEnvPreview(projectId.value, item)
    if (token !== revision) return
    lines.value = result
    const previous = existing && existing.source.kind === item.kind && existing.source.name === item.name
    const last = result[result.length - 1]?.line ?? 0
    anchor.value = previous ? Math.min(existing.lines[0], last) : 0
    cursor.value = previous ? Math.min(existing.lines[1], last) : 0
    if (previous) void nextTick(() => list.value?.querySelector('[tabindex="0"]')?.scrollIntoView({ block: 'nearest' }))
  } catch (e) {
    if (token === revision) error.value = asDbError(e).message
  } finally {
    if (token === revision) loading.value = false
  }
}

async function loadSources(): Promise<void> {
  const token = ++revision
  source.value = undefined
  lines.value = []
  sources.value = []
  error.value = ''
  loading.value = true
  try {
    const result = await dbEnvSources(projectId.value)
    if (token !== revision) return
    sources.value = result
    const previous = result.find(s => s.kind === existing?.source.kind && s.name === existing?.source.name)
    if (previous || result.length) await preview(previous ?? result[0])
    else error.value = 'No env sources available for this project.'
  } catch (e) {
    if (token === revision) error.value = asDbError(e).message
  } finally {
    if (token === revision) loading.value = false
  }
}

async function loadProjects(): Promise<void> {
  loading.value = true
  error.value = ''
  try {
    projects.value = await dbEnvProjects()
    if (!projectId.value) projectId.value = projects.value[0]?.id ?? ''
    if (project.value) await loadSources()
    else error.value = projectId.value ? 'This project is no longer in Kova.' : 'Add a project to Kova first.'
  } catch (e) { error.value = asDbError(e).message }
  finally { loading.value = false }
}
onMounted(loadProjects)

let mappedRange = ''
async function chooseType(): Promise<void> {
  if (!source.value || !selected.value.length || busy.value) return
  busy.value = 'guess'
  error.value = ''
  success.value = ''
  try {
    const bounds = range.value
    if (!initialized || mappedRange !== bounds.join()) {
      const guess = await dbEnvGuess(projectId.value, source.value, bounds)
      const previous = existing && existing.source.name === source.value.name && existing.source.kind === source.value.kind && existing.lines.join() === bounds.join()
      keys.value = mappedKeys(previous ? existing.keys : guess.keys, selected.value)
      kind.value = previous ? props.existing!.kind : guess.kind
      production.value = previous ? props.existing!.production : !!props.existing?.production || guess.production
      tls.value = props.existing?.tls ?? 'prefer'
      redisTls.value = props.existing?.kind === 'redis' && props.existing.tls === 'require' ? 'require' : 'prefer'
      name.value = props.existing?.name ?? guess.name
      group.value = props.existing?.group ?? ''
      color.value = props.existing?.color ?? 'amber'
      initialized = true
      mappedRange = bounds.join()
    }
    step.value = 2
  } catch (e) { error.value = asDbError(e).message }
  finally { busy.value = null }
}

watch([kind, keys, production, tls, redisTls, name, color, group], () => { result.value = undefined; success.value = ''; error.value = '' }, { deep: true })

async function submit(test: boolean): Promise<void> {
  if (!source.value || busy.value) return
  const link: EnvLink = { projectId: projectId.value, source: source.value, lines: range.value, keys: mappedKeys(keys.value, selected.value) }
  const input: ConnectionInput = { ...blankInput(kind.value), id: props.existing?.id ?? null, name: name.value.trim(), color: color.value,
    group: group.value.trim() || null, production: production.value, tls: sqlServer.value ? tls.value : kind.value === 'redis' ? redisTls.value : 'prefer' }
  error.value = ''
  success.value = ''
  result.value = undefined
  if (!input.name) { error.value = 'Give this connection a name.'; return }
  if (!Object.keys(link.keys).length) { error.value = 'Choose at least one key.'; return }
  busy.value = test ? 'test' : 'save'
  try {
    if (test) {
      const testResult = await dbEnvTest(input, link)
      result.value = testResult
      void nextTick(() => mapping.value?.querySelector('.test-result')?.scrollIntoView({ block: 'nearest' }))
      if (!testResult.ok) error.value = testResult.error?.message ?? 'Connection failed.'
      else success.value = 'Connected · ' + (testResult.serverVersion ?? name.value) + ' · ' + testResult.steps.reduce((sum, s) => sum + s.ms, 0) + ' ms'
    } else emit('saved', await dbEnvSave(input, link))
  } catch (e) { error.value = asDbError(e).message }
  finally { busy.value = null }
}
</script>

<template>
  <Modal :title="title" width="940px" @close="busy !== 'save' && emit('close')">
    <template #head><span class="kd-help">Step {{ step }} of 2 · {{ step === 1 ? 'select the lines' : 'type and keys' }}</span></template>
    <template v-if="step === 1">
      <div class="kd-row sources">
        <select v-if="!props.projectId && !existing && projects.length" v-model="projectId" class="kd-input" aria-label="Project" :disabled="!!busy" @change="loadSources">
          <option v-for="p in projects" :key="p.id" :value="p.id">{{ p.name }}</option>
        </select>
        Source
        <div class="kd-seg" role="group" aria-label="Env source">
          <button v-for="s in sources" :key="s.kind + s.name" type="button" :aria-pressed="source === s" :disabled="!!busy" @click="preview(s)">
            {{ s.name }}{{ s.kind === 'file' ? ' file' : '' }}
          </button>
        </div>
        <span class="kd-sp"></span>{{ lines.length }} lines · Secrets are hidden
      </div>
      <div v-if="loading" class="kd-dbody" role="status">Loading env…</div>
      <div v-else-if="!lines.length" class="kd-dbody">
        <span v-if="!error">No lines in this source. Choose a different source.</span>
        <button type="button" class="kd-btn" @click="source ? preview(source) : loadProjects()">Retry</button>
      </div>
      <div v-else class="env-block" :inert="!!busy">
        <div ref="list" role="listbox" aria-label="Env lines" aria-multiselectable="true" class="env-list">
          <div v-for="(row, i) in lines" :key="row.line" role="option" class="env-line" :class="{ used: row.usedBy }"
            :tabindex="(cursor || lines[0].line) === row.line ? 0 : -1" :aria-selected="row.line >= range[0] && row.line <= range[1]"
            @mousedown.left="move(row.line, $event.shiftKey)" @mouseenter="$event.buttons === 1 && move(row.line, true)"
            @keydown="onKey($event, i)" @keydown.space.prevent="move(row.line, $event.shiftKey)" @keydown.enter.prevent="move(row.line, $event.shiftKey)">
            <span class="line-no">{{ row.line }}</span>
            <span v-if="row.key">{{ row.key }}=</span><span class="kd-faint">{{ row.secret ? '••••••••' : row.value }}</span>
            <span v-if="row.usedBy" class="used-by">{{ row.usedBy }}</span>
          </div>
        </div>
        <aside class="selection">
          <b>Selected</b>
          <span v-if="anchor">{{ range[0] === range[1] ? 'Line ' + range[0] : 'Lines ' + range[0] + ' to ' + range[1] }} · {{ selected.length }} {{ selected.length === 1 ? 'key' : 'keys' }}</span>
          <div class="kd-row chips"><code v-for="row in selected" :key="row.line">{{ row.key }}</code></div>
          <p v-if="used.length" class="warning">Some lines are already used by {{ used.join(', ') }}. You can link them again.</p>
          <span class="kd-help">Drag across lines, or click one and Shift-click another. Each block becomes one connection.</span>
        </aside>
      </div>
    </template>
    <div v-else ref="mapping" class="kd-dbody" :inert="!!busy">
      <b>Type</b>
      <div class="kd-row chips" role="group" aria-label="Database type">
        <button v-for="type in DB_TYPES.filter(t => t.kind)" :key="type.id" type="button" class="kd-btn" :aria-pressed="kind === type.kind" @click="type.kind && (kind = type.kind)">
          <span class="kd-help">{{ type.initials }}</span> {{ type.label }}
        </button>
      </div>
      <table class="mapping">
        <thead><tr><th>Field</th><th>Key from the selected lines</th><th>Value now</th></tr></thead>
        <tbody><tr v-for="(label, field) in fields" :key="field">
          <td>{{ label }}</td>
          <td><select v-model="keys[field]" @change="remap(field)" class="kd-input mono" :aria-label="'Key for ' + label">
            <option :value="undefined">None</option>
            <option v-for="row in selected" :key="row.line" :value="row.key">{{ row.key }}</option>
          </select></td>
          <td class="kd-mono">{{ previewValue(keys[field], selected) }}</td>
        </tr></tbody>
      </table>
      <div class="kd-row chips">
        <label>Name<input v-model="name" class="kd-input" /></label>
        <label>Folder<input v-model="group" class="kd-input" list="link-folders" /></label>
        <datalist id="link-folders"><option v-for="g in groupNames(db.connections)" :key="g">{{ g }}</option></datalist>
        <div>Color<div class="kd-row">
          <button v-for="item in COLORS" :key="item" type="button" class="swatch" :aria-label="'Color ' + item" :aria-pressed="color === item" :style="{ background: colorCss(item, '') }" @click="color = item"></button>
        </div></div>
      </div>
      <div v-if="sqlServer" class="kd-row chips">
        <label>SSL/TLS
          <select v-model="tls" class="kd-input">
            <option value="prefer">Prefer</option>
            <option value="require">Require</option>
            <option value="off">Off</option>
          </select>
        </label>
        <span class="kd-help">Require encrypts the connection. A URL that requires TLS takes priority.</span>
      </div>
      <div v-else-if="kind === 'redis'" class="kd-row chips">
        <label>SSL/TLS
          <select v-model="redisTls" class="kd-input">
            <option value="prefer">Auto</option>
            <option value="require">Require</option>
          </select>
        </label>
        <span class="kd-help">Auto uses TLS for Azure Cache on port 6380, rediss:// URLs and REDIS_SCHEME=tls.</span>
      </div>
      <div class="kd-row"><button type="button" class="kd-tog danger" role="switch" aria-label="Production connection" :aria-checked="production" @click="production = !production"></button>
        Production connection <span class="kd-help">Enabled by default for remote hosts.</span>
      </div>
      <TestSteps v-if="result" class="test-result" :result="result" :tunnel="null" host="" user="" />
    </div>
    <div v-if="error" role="alert" class="err">{{ error }}</div>
    <template #foot>
      <template v-if="step === 1">
        <span class="kd-help">Only the key names are kept. Values are read from the env each time you connect.</span>
        <span class="kd-sp"></span>
        <button type="button" class="kd-btn quiet" @click="emit('close')">Cancel</button>
        <button type="button" class="kd-btn pri" :disabled="!selected.length || !!busy" @click="chooseType">Choose type</button>
      </template>
      <template v-else>
        <button type="button" class="kd-btn" :disabled="!!busy" @click="submit(true)">Test connection</button>
        <span v-if="busy" role="status">Working…</span>
        <span v-else-if="success" class="kd-res ok" role="status">{{ success }}</span>
        <span class="kd-sp"></span>
        <button type="button" class="kd-btn quiet" :disabled="!!busy" @click="step = 1; result = undefined; error = ''">Back</button>
        <button type="button" class="kd-btn pri" :disabled="!!busy" @click="submit(false)">{{ existing ? 'Save changes' : 'Add connection' }}</button>
      </template>
    </template>
  </Modal>
</template>

<style scoped>
.sources { flex: none; flex-wrap: wrap; padding: 10px 16px; border-bottom: 1px solid var(--border); overflow: auto; max-height: 130px; }
.sources select { width: min(180px, 100%); }
.sources .kd-seg { flex-wrap: wrap; max-width: 100%; }
.env-block { display: flex; flex: 1 1 auto; min-height: 0; overflow: hidden; }
.env-list { flex: 1; min-width: 0; overflow: auto; background: var(--bg); user-select: none; font: 12px/22px var(--font-mono); padding: 6px 0; }
.env-line { display: flex; width: max-content; min-width: 100%; padding-right: 12px; white-space: pre; cursor: pointer; }
.env-line:focus-visible, .swatch:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.env-line[aria-selected=true] { background: color-mix(in srgb, var(--accent) 16%, transparent); box-shadow: inset 2px 0 var(--accent); }
.line-no { width: 40px; flex: none; text-align: right; padding-right: 12px; color: var(--faint); }
.used { color: var(--muted); }
.used-by { margin-left: auto; padding-left: 10px; color: var(--amber); font: 12px var(--font-sans); }
.selection { width: min(280px, 38%); padding: 14px 16px; border-left: 1px solid var(--border); display: flex; flex-direction: column; gap: 12px; overflow: auto; }
.chips { flex-wrap: wrap; }
.chips code { font: 12px var(--font-mono); border-radius: var(--radius-xs); padding: 2px 6px; border: 1px solid var(--border); background: var(--surface2); overflow-wrap: anywhere; }
.warning { color: var(--amber); }
.mapping { border-collapse: collapse; text-align: left; table-layout: fixed; }
.mapping td, .mapping th { border-bottom: 1px solid var(--border); padding: 5px 8px; overflow-wrap: anywhere; }
.mapping th { color: var(--muted); }
.swatch { width: 22px; height: 22px; border: 1px solid var(--border-strong); border-radius: 50%; }
.swatch[aria-pressed=true], .chips button[aria-pressed=true] { outline: 2px solid var(--accent); }
.err { padding: 8px 16px; color: var(--red); overflow-wrap: anywhere; }
</style>
