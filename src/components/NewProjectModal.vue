<script setup lang="ts">
// New project: buat project dari template dengan perintah resmi, output
// langsung di dialog, lalu project masuk ke Kova dengan port dan perintah
// start terdeteksi. Gagal di tengah: folder tidak dihapus.
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import UiModal from '@/components/ui/UiModal.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import { useConfig } from '@/composables/useConfig'
import { useProjectActions } from '@/composables/useProjectActions'
import { useToast } from '@/composables/useToast'
import type { Project } from '@/types/mise'
import { STARTER_KITS, TEMPLATES, templateInfo, type StarterKitId, type TemplateId } from '@/utils/newProject'

const emit = defineEmits<{ added: [id: string] }>()
const actions = useProjectActions()
const { addProject } = useConfig()
const toast = useToast()

interface Runtimes { tool: string; mise: boolean; installed: string[]; uv: boolean }
interface Suggestion { name: string; port: number; detection: { kind: string; label: string; command: string } }
interface Created { path: string; suggestion: Suggestion; notes: string[] }

const PARENT_KEY = 'kova.newProject.parent'
function savedParent(): string {
  try {
    return localStorage.getItem(PARENT_KEY) ?? ''
  } catch {
    return ''
  }
}

const template = ref<TemplateId>('laravel')
const name = ref('')
const parent = ref(savedParent())
const version = ref('')
const runtimes = ref<Runtimes | null>(null)
// AU: service Kova untuk project Laravel baru.
const database = ref<'' | 'mysql' | 'postgres'>('')
const cache = ref<'' | 'redis'>('')
const mail = ref(true)
const kit = ref<StarterKitId>('none')
const migrate = ref(true)
const notes = ref<string[]>([])
const laravel = computed(() => template.value === 'laravel')
const dbOptions = [
  { value: '', label: 'None (SQLite from the template)' },
  { value: 'mysql', label: 'MySQL' },
  { value: 'postgres', label: 'PostgreSQL' },
]
const cacheOptions = [
  { value: '', label: 'None' },
  { value: 'redis', label: 'Redis' },
]
const nameError = ref('')
const target = ref('')

type Phase = 'form' | 'running' | 'done' | 'failed'
const phase = ref<Phase>('form')
const job = ref('')
const output = ref<{ line: string; kind: string }[]>([])
const step = ref<{ index: number; total: number; label: string } | null>(null)
const failure = ref('')
const created = ref<Project | null>(null)
const cancelling = ref(false)
const logEl = ref<HTMLElement | null>(null)

const info = computed(() => templateInfo(template.value))
const versionOptions = computed(() => [
  { value: '', label: runtimes.value?.mise ? 'Default (global or PATH)' : 'Tools on PATH' },
  ...(runtimes.value?.installed ?? []).map((v) => ({ value: v, label: `${info.value.toolLabel} ${v}` })),
])
const commandPreview = computed(() => info.value.preview(name.value.trim() || 'my-app', runtimes.value?.uv ?? false, laravel.value ? kit.value : 'none'))
// NA6: starter kit diunduh Composer; tanpa internet langkah ini pasti gagal.
// null = belum/sedang dicek, cek ulang lewat Try again.
const online = ref<boolean | null>(null)
const checkingOnline = ref(false)
const kitOffline = computed(() => laravel.value && kit.value !== 'none' && online.value === false)
async function checkOnline(): Promise<void> {
  checkingOnline.value = true
  try {
    online.value = await invoke<boolean>('scaffold_online')
  } catch {
    // Cek tidak jalan: jangan menghalangi, Composer yang akan memberi tahu.
    online.value = true
  } finally {
    checkingOnline.value = false
  }
}
watch([kit, template], () => {
  if (laravel.value && kit.value !== 'none' && online.value !== true && !checkingOnline.value) void checkOnline()
})
const canCreate = computed(() => phase.value === 'form' && !!name.value.trim() && !!parent.value && !nameError.value && !!target.value && !kitOffline.value)

async function loadRuntimes(): Promise<void> {
  runtimes.value = null
  version.value = ''
  try {
    runtimes.value = await invoke<Runtimes>('scaffold_runtimes', { template: template.value })
  } catch {
    runtimes.value = { tool: info.value.tool, mise: false, installed: [], uv: false }
  }
}

let checkTimer: ReturnType<typeof setTimeout> | undefined
function scheduleCheck(): void {
  clearTimeout(checkTimer)
  target.value = ''
  nameError.value = ''
  const n = name.value.trim()
  if (!n || !parent.value) return
  checkTimer = setTimeout(async () => {
    try {
      target.value = await invoke<string>('scaffold_check', { template: template.value, parent: parent.value, name: n })
      nameError.value = ''
    } catch (e) {
      target.value = ''
      nameError.value = String(e)
    }
  }, 200)
}
watch([name, parent, template], scheduleCheck)
watch(template, () => void loadRuntimes())
watch(
  () => actions.creating.value,
  (on) => {
    if (!on) return
    phase.value = 'form'
    output.value = []
    failure.value = ''
    created.value = null
    online.value = null
    if (laravel.value && kit.value !== 'none') void checkOnline()
    void loadRuntimes()
    scheduleCheck()
  },
)

async function chooseParent(): Promise<void> {
  try {
    const picked = await openDialog({ directory: true, multiple: false, title: 'Create the project in' })
    if (typeof picked === 'string') {
      parent.value = picked
      try {
        localStorage.setItem(PARENT_KEY, picked)
      } catch {
        // Hanya kenyamanan; tanpa penyimpanan tetap jalan.
      }
    }
  } catch (e) {
    toast.error(`Could not open the folder picker: ${String(e)}`)
  }
}

let offOut: UnlistenFn | null = null
let offStep: UnlistenFn | null = null
async function listenJob(id: string): Promise<void> {
  offOut?.()
  offStep?.()
  offOut = await listen<{ job: string; line: string; kind: string }>('scaffold://output', async ({ payload }) => {
    if (payload.job !== id) return
    output.value.push({ line: payload.line, kind: payload.kind })
    if (output.value.length > 2000) output.value.splice(0, output.value.length - 2000)
    await nextTick()
    logEl.value?.scrollTo({ top: logEl.value.scrollHeight })
  })
  offStep = await listen<{ job: string; index: number; total: number; label: string }>('scaffold://step', ({ payload }) => {
    if (payload.job === id) step.value = payload
  })
}
onBeforeUnmount(() => {
  offOut?.()
  offStep?.()
  clearTimeout(checkTimer)
})

async function create(): Promise<void> {
  if (!canCreate.value) return
  job.value = crypto.randomUUID()
  output.value = []
  step.value = null
  failure.value = ''
  notes.value = []
  cancelling.value = false
  phase.value = 'running'
  await listenJob(job.value)
  try {
    const r = await invoke<Created>('scaffold_run', {
      job: job.value,
      template: template.value,
      parent: parent.value,
      name: name.value.trim(),
      version: version.value || null,
      taken: actions.takenPorts(''),
      connect: laravel.value
        ? { database: database.value || null, cache: cache.value || null, mail: mail.value, migrate: !!database.value && migrate.value }
        : null,
      kit: laravel.value ? kit.value : null,
    })
    notes.value = r.notes ?? []
    const p = await addProject(r.path, {
      name: r.suggestion.name,
      kind: r.suggestion.detection.label || undefined,
      command: r.suggestion.detection.command,
      port: r.suggestion.port,
    })
    created.value = p
    phase.value = 'done'
  } catch (e) {
    failure.value = String(e)
    phase.value = 'failed'
  }
}

async function cancel(): Promise<void> {
  cancelling.value = true
  await invoke('scaffold_cancel', { job: job.value }).catch(() => {})
}

async function startCreated(): Promise<void> {
  const p = created.value
  if (!p) return
  close()
  await actions.start(p)
}

async function openFolder(): Promise<void> {
  if (!target.value) return
  await invoke('project_open_in', { target: 'folder', path: target.value, projectId: null }).catch((e) => toast.error(String(e)))
}

function close(): void {
  if (phase.value === 'running') return
  actions.creating.value = false
  if (phase.value === 'done') {
    if (created.value) emit('added', created.value.id)
    name.value = ''
  }
  phase.value = 'form'
}

const title = computed(() => {
  if (phase.value === 'running') return `Creating ${name.value.trim()}`
  if (phase.value === 'done') return `${created.value?.name ?? name.value.trim()} is ready`
  if (phase.value === 'failed') return 'The project was not created'
  return 'New project'
})
</script>

<template>
  <UiModal :open="actions.creating.value" :title="title" @close="close">
    <div v-if="phase === 'form'" class="np">
      <UiSegmented v-model="template" :options="TEMPLATES.map((t) => ({ value: t.id, label: t.label }))" label="Template" />
      <p class="np-dim">{{ info.description }}</p>
      <UiInput
        v-model="name"
        mono
        label="Folder name"
        placeholder="my-app"
        :error="nameError || undefined"
        :help="nameError ? undefined : 'Letters, numbers, dots, - and _.'"
        :maxlength="64"
        data-autofocus
        @keydown.enter="create"
      />
      <div class="np-loc">
        <div class="np-loc-text">
          <span class="np-label">Location</span>
          <span class="np-mono">{{ parent || 'Not chosen yet' }}</span>
        </div>
        <UiButton @click="chooseParent">{{ parent ? 'Change' : 'Choose folder' }}</UiButton>
      </div>
      <UiInput
        v-model="version"
        as="select"
        :label="`${info.toolLabel} version`"
        :options="versionOptions"
        :disabled="!runtimes"
        :help="runtimes && !runtimes.mise ? 'mise is not installed, so Kova uses the tools on PATH.' : version ? 'Kova also writes mise.toml in the new folder.' : undefined"
      />
      <fieldset v-if="laravel" class="np-kits">
        <legend class="np-label">Starter kit</legend>
        <div class="np-kit-grid" role="radiogroup" aria-label="Starter kit">
          <label v-for="k in STARTER_KITS" :key="k.id" class="np-kit" :class="{ 'np-kit--on': kit === k.id }">
            <input v-model="kit" type="radio" name="np-kit" :value="k.id" class="np-kit-input" />
            <b>{{ k.label }}</b>
            <span>{{ k.detail }}</span>
          </label>
        </div>
        <div v-if="kitOffline" class="np-offline" role="alert">
          <b>Starter kits aren't available offline</b>
          <span>Composer downloads them from Packagist and GitHub, and neither answered. Connect to the internet, then try again.</span>
          <div><UiButton size="sm" :disabled="checkingOnline" @click="checkOnline">{{ checkingOnline ? 'Checking…' : 'Try again' }}</UiButton></div>
        </div>
        <p v-else-if="kit !== 'none'" class="np-dim">Starter kits are the official Laravel repositories, downloaded with Composer, so this step needs internet. Kova also runs npm install and the first build.</p>
      </fieldset>
      <fieldset v-if="laravel" class="np-services">
        <legend class="np-label">Services</legend>
        <div class="np-row">
          <UiInput v-model="database" as="select" label="Database" :options="dbOptions" help="Kova starts it and creates a database named after the folder." />
          <UiInput v-model="cache" as="select" label="Cache" :options="cacheOptions" />
        </div>
        <div class="np-switch">
          <UiToggle size="sm" label="Send mail to Mailpit" :on="mail" @click="mail = !mail" />
          <span>Send mail to Mailpit</span>
        </div>
        <div v-if="database" class="np-switch">
          <UiToggle size="sm" label="Run the first migration" :on="migrate" @click="migrate = !migrate" />
          <span>Run the first migration</span>
        </div>
        <p class="np-dim">Kova writes these to the new project's .env.</p>
      </fieldset>
      <div class="np-preview">
        <span class="np-label">Kova runs</span>
        <code v-for="(c, i) in commandPreview" :key="i" class="np-mono">{{ c }}</code>
      </div>
      <p v-if="info.note" class="np-dim">{{ info.note }}</p>
    </div>

    <div v-else class="np">
      <p v-if="phase === 'running'" class="np-step" role="status">
        {{ step ? `Step ${step.index + 1} of ${step.total}: ${step.label}` : 'Starting…' }}
      </p>
      <UiBanner v-else-if="phase === 'failed'" tone="err" title="A command failed">{{ failure }}</UiBanner>
      <UiBanner v-else tone="ok" :title="`Added ${created?.name ?? ''} to Projects`">
        {{ created?.command ? `Start runs ${created.command} on localhost:${created.port}.` : 'Kova did not find a start command; set one in Project settings.' }}
      </UiBanner>
      <UiBanner v-for="(n, i) in notes" :key="i" tone="warn" title="Check this">{{ n }}</UiBanner>
      <pre ref="logEl" class="np-log" aria-label="Command output" tabindex="0"><template v-for="(o, i) in output" :key="i"><span :class="`np-${o.kind}`">{{ o.line }}</span>
</template></pre>
    </div>

    <template #footer>
      <template v-if="phase === 'form'">
        <UiButton variant="quiet" size="md" @click="close">Cancel</UiButton>
        <UiButton variant="primary" size="md" :disabled="!canCreate" @click="create">Create project</UiButton>
      </template>
      <template v-else-if="phase === 'running'">
        <UiButton size="md" :loading="cancelling" :disabled="cancelling" @click="cancel">Cancel</UiButton>
      </template>
      <template v-else-if="phase === 'failed'">
        <UiButton variant="quiet" size="md" @click="close">Close</UiButton>
        <UiButton size="md" @click="openFolder">Open folder</UiButton>
        <UiButton variant="primary" size="md" @click="phase = 'form'; scheduleCheck()">Back</UiButton>
      </template>
      <template v-else>
        <UiButton variant="quiet" size="md" @click="close">Close</UiButton>
        <UiButton variant="primary" size="md" :disabled="!created?.command" @click="startCreated">Start</UiButton>
      </template>
    </template>
  </UiModal>
</template>

<style scoped>
.np { display: flex; flex-direction: column; gap: var(--space-4); min-width: 0; font-size: var(--text-sm); }
.np-dim { margin: 0; color: var(--faint); font-size: var(--text-xs); }
.np-label { font-size: var(--text-xs); font-weight: 500; color: var(--muted); }
.np-mono { font-family: var(--font-mono); font-size: var(--text-xs); overflow-wrap: anywhere; }
.np-services { display: flex; flex-direction: column; gap: var(--space-3); margin: 0; padding: var(--space-3); border: 1px solid var(--border); border-radius: var(--radius-md); }
.np-services legend { padding: 0 var(--space-1); }
.np-row { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: var(--space-3); }
.np-switch { display: flex; gap: var(--space-2); align-items: center; font-size: var(--text-xs); color: var(--muted); }
.np-loc { display: flex; gap: var(--space-3); align-items: center; }
.np-loc-text { display: flex; flex-direction: column; gap: 2px; flex: 1; min-width: 0; }
.np-preview { display: flex; flex-direction: column; gap: 2px; padding: var(--space-2) var(--space-3); border: 1px solid var(--border); border-radius: var(--radius-md); background: var(--bg); }
.np-step { margin: 0; color: var(--muted); font-size: var(--text-xs); }
.np-log {
  margin: 0;
  padding: var(--space-2) var(--space-3);
  min-height: 160px;
  max-height: 320px;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--bg-sunken);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  line-height: 1.5;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  color: var(--text);
}
.np-log:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
.np-cmd { color: var(--accent); }
.np-done { color: var(--green); }
.np-offline { display: flex; flex-direction: column; gap: 4px; padding: var(--space-3); border: 1px dashed var(--border-strong); border-radius: var(--radius-md); font-size: var(--text-sm); }
.np-offline span { color: var(--muted); font-size: var(--text-xs); }
.np-kits { border: 0; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-2); }
.np-kit-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(130px, 1fr)); gap: var(--space-2); }
.np-kit { position: relative; display: flex; flex-direction: column; gap: 2px; padding: 8px 10px; border: 1px solid var(--border); border-radius: var(--radius-sm); cursor: pointer; font-size: var(--text-sm); }
.np-kit span { font-size: var(--text-xs); color: var(--muted); }
.np-kit--on { border-color: var(--accent); }
.np-kit:focus-within { outline: 2px solid var(--accent); outline-offset: 1px; }
.np-kit-input { position: absolute; opacity: 0; pointer-events: none; }
</style>
