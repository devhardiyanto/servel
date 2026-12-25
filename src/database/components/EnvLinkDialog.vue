<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { asDbError, dbEnvGuess, dbEnvPreview, dbEnvProjects, dbEnvSources,
  type Connection, type ConnectionInput, type EnvLine, type EnvLink, type EnvProject, type EnvSource, type Secrets } from '../api'
import { blankInput, inputFrom } from '../connections'
import { editLines, isPicked, lineRange, mappedKeys, pickBounds, selectedLines, selectionCount, togglePick } from '../envLink'
import { queryPreferences } from '../queryState'
import Icon from './Icon.vue'
import ConnectionForm from './ConnectionForm.vue'
import Modal from './Modal.vue'

const props = defineProps<{ projectId?: string; existing?: Connection }>()
const emit = defineEmits<{ close: []; saved: [connection: Connection, connect: boolean] }>()
const existing = props.existing?.link
const projects = ref<EnvProject[]>([])
const projectId = ref(existing?.projectId ?? props.projectId ?? '')
const project = computed(() => projects.value.find(item => item.id === projectId.value))
const sources = ref<EnvSource[]>([])
const source = ref<EnvSource>()
const lines = ref<EnvLine[]>([])
const loading = ref(true)
const busy = ref<'guess' | null>(null)
const error = ref('')
const draft = ref<{ input: ConnectionInput; link: EnvLink; rows: EnvLine[]; pending?: Secrets }>()
const step = ref<1 | 2>(1)
const list = ref<HTMLElement>()
watch(step, async value => {
  await nextTick()
  if (value === 1) list.value?.querySelector<HTMLElement>('[tabindex="0"]')?.focus()
})
const anchor = ref(0)
const cursor = ref(0)
const range = computed(() => lineRange(anchor.value, cursor.value))
// Ctrl+Klik memilih baris lepas; kosong = blok anchor sampai cursor.
const picks = ref<number[]>([])
const selected = computed(() => selectedLines(lines.value, range.value, picks.value))
const used = computed(() => [...new Set(selected.value.map(row => row.usedBy).filter(Boolean))])
const sourcePath = computed(() => {
  const item = source.value
  if (!item) return ''
  if (item.kind !== 'file') return item.name
  const root = project.value?.path ?? ''
  const slash = root.includes('\\') ? '\\' : '/'
  return root ? root.replace(/[\\/]+$/, '') + slash + item.name : item.name
})
const title = computed(() => props.existing ? 'Edit connection · ' + props.existing.name : project.value ? 'Add connection from ' + project.value.name + ' env' : 'Add connection from env')
let revision = 0

function pick(line: number): void {
  picks.value = togglePick(picks.value, range.value, line)
  cursor.value = line
}

function press(e: MouseEvent | KeyboardEvent, line: number): void {
  if (e.ctrlKey || e.metaKey) pick(line)
  else move(line, e.shiftKey)
}

function move(line: number, extend: boolean, focus = false): void {
  picks.value = []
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

async function preview(item: EnvSource): Promise<boolean> {
  const token = ++revision
  source.value = item
  lines.value = []
  loading.value = true
  error.value = ''

  try {
    const result = await dbEnvPreview(projectId.value, item)
    if (token !== revision) return false
    lines.value = result
    const previous = existing && existing.source.kind === item.kind && existing.source.name === item.name
    const last = result[result.length - 1]?.line ?? 0
    anchor.value = previous ? Math.min(existing.lines[0], last) : 0
    cursor.value = previous ? Math.min(existing.lines[1], last) : 0
    picks.value = previous ? (existing.picks ?? []).filter(line => line <= last) : []
    if (previous) void nextTick(() => list.value?.querySelector('[tabindex="0"]')?.scrollIntoView({ block: 'nearest' }))
    return true
  } catch (e) {
    if (token === revision) error.value = asDbError(e).message
    return false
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
    if (previous && existing && props.existing) {
      if (!await preview(previous)) return
      draft.value = { input: inputFrom(props.existing), link: existing, rows: editLines(lines.value, existing.lines, existing.keys) }
      step.value = 2
    } else if (result.length) await preview(result[0])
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

function changeSource(input: ConnectionInput, link: EnvLink, pending: Secrets) {
  if (draft.value) draft.value = { ...draft.value, input, link, pending }
  step.value = 1
}

async function chooseType(): Promise<void> {
  if (!source.value || !selected.value.length || busy.value) return
  busy.value = 'guess'
  error.value = ''
  try {
    const bounds = pickBounds(range.value, picks.value)
    const chosen = [...picks.value]
    const last = draft.value?.link.projectId === projectId.value ? draft.value : undefined
    if (!last || last.link.source.name !== source.value.name || last.link.source.kind !== source.value.kind ||
      last.link.lines.join() !== bounds.join() || (last.link.picks ?? []).join() !== chosen.join()) {
      const guess = await dbEnvGuess(projectId.value, source.value, bounds, chosen)
      const input = last?.input ?? { ...blankInput(guess.kind), id: props.existing?.id ?? null,
        name: props.existing?.name ?? guess.name, group: props.existing?.group ?? null, color: props.existing?.color ?? 'amber',
        production: !!props.existing?.production || (guess.production && queryPreferences.value.remoteReadOnly) }
      draft.value = { pending: last?.pending, input: { ...input, production: input.production || (guess.production && queryPreferences.value.remoteReadOnly) }, rows: selected.value,
        link: { projectId: projectId.value, source: source.value, lines: bounds, picks: chosen.length ? chosen : undefined,
          overrides: last?.link.overrides, keys: mappedKeys(guess.keys, selected.value) } }
    }
    step.value = 2
  } catch (e) { error.value = asDbError(e).message }
  finally { busy.value = null }
}

</script>

<template>
  <ConnectionForm v-if="step === 2 && draft" :initial="draft.input" :existing="props.existing ?? null"
    :env="{ ...draft, project: project?.name ?? 'project' }" section="general" :is-new="!existing" @change-source="changeSource" @close="emit('close')"
    @saved="(connection, connect) => emit('saved', connection, connect)" />
  <Modal v-else :title="title" width="940px" @close="emit('close')">
    <template #head>
      <span class="kd-help">Step 1 of 2 · select the lines</span>
    </template>
    <div class="kd-row sources" :inert="loading">
      <select v-if="!props.projectId && !existing && projects.length" v-model="projectId" class="kd-input" aria-label="Project" :disabled="!!busy" @change="loadSources">
        <option v-for="p in projects" :key="p.id" :value="p.id">{{ p.name }}</option>
      </select>
      Source
      <div class="kd-seg" role="group" aria-label="Env source">
        <button v-for="s in sources" :key="s.kind + s.name" type="button" :aria-pressed="source === s" :disabled="!!busy" @click="preview(s)">
          {{ s.name }}{{ s.kind === 'file' ? ' file' : '' }}
        </button>
      </div>
      <span v-if="lines.length" class="path" :title="sourcePath"><Icon name="file" /><span>{{ sourcePath }} · {{ lines.length }} lines</span></span>
      <span class="kd-sp"></span>Secrets are hidden
    </div>
    <div v-if="loading" class="kd-dbody" role="status">Loading env…</div>
    <div v-else-if="!lines.length" class="kd-dbody">
      <span v-if="!error">No lines in this source. Choose a different source.</span>
      <button type="button" class="kd-btn" @click="source ? preview(source) : loadProjects()">Retry</button>
    </div>
    <div v-else class="env-block" :inert="!!busy">
      <div ref="list" role="listbox" aria-label="Env lines" aria-multiselectable="true" class="env-list">
        <div v-for="(row, i) in lines" :key="row.line" role="option" class="env-line" :class="{ used: row.usedBy }"
          :tabindex="(cursor || lines[0].line) === row.line ? 0 : -1" :aria-selected="(!!anchor || picks.length > 0) && isPicked(row.line, range, picks)"
          @mousedown.left="press($event, row.line)" @mouseenter="$event.buttons === 1 && !$event.ctrlKey && !$event.metaKey && move(row.line, true)"
          @keydown="onKey($event, i)" @keydown.space.prevent="press($event, row.line)" @keydown.enter.prevent="press($event, row.line)">
          <span class="line-no">{{ row.line }}</span>
          <span v-if="row.key">{{ row.key }}=</span><span class="kd-faint">{{ row.secret ? '••••••••' : row.value }}</span>
          <span v-if="row.usedBy && lines[i - 1]?.usedBy !== row.usedBy" class="used-by"><Icon name="link" :size="12" />{{ row.usedBy }}</span>
        </div>
      </div>
      <aside class="selection">
        <span class="kd-help"><b>Selected</b></span>
        <span v-if="anchor || picks.length">{{ selectionCount(range, picks, selected.length) }}</span>
        <div class="kd-row chips"><code v-for="row in selected" :key="row.line">{{ row.key }}</code></div>
        <p v-if="used.length" class="warning"><Icon name="warn" /><span>Some of these lines already make <b>{{ used.join(', ') }}</b>. Selecting them again creates a second connection to the same database.</span></p>
        <span class="kd-help">Drag across lines, or click one and Shift-click another. Ctrl-click adds or removes single lines. The selection becomes one connection.</span>
      </aside>
    </div>
    <div v-if="error" role="alert" class="err">{{ error }}</div>
    <template #foot>
      <span class="kd-help">Only the key names are kept. Values are read from the env each time you connect.</span>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn quiet" @click="emit('close')">Cancel</button>
      <button type="button" class="kd-btn pri" :disabled="!selected.length || !!busy" @click="chooseType">Choose type</button>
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
.path { display: inline-flex; align-items: center; gap: 6px; min-width: 0; color: var(--muted); font-size: 12px; }
.path span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.env-line[aria-selected=true] .line-no { color: var(--accent); }
.used { color: var(--faint); }
.used-by { display: inline-flex; align-items: center; gap: 6px; margin-left: auto; padding-left: 10px; font: 12px/22px var(--font-sans); }
.selection { width: min(280px, 38%); padding: 14px 16px; border-left: 1px solid var(--border); display: flex; flex-direction: column; gap: 12px; overflow: auto; }
.chips { flex-wrap: wrap; }
.chips code { font: 12px var(--font-mono); border-radius: var(--radius-xs); padding: 2px 6px; border: 1px solid var(--border); background: var(--surface2); overflow-wrap: anywhere; }
.warning { display: flex; gap: 8px; margin: 0; padding: 8px 10px; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--bg); color: var(--muted); font-size: 12px; }
.warning .kd-icon { flex: none; margin-top: 2px; color: var(--amber); }
.err { padding: 8px 16px; color: var(--red); overflow-wrap: anywhere; }
</style>
