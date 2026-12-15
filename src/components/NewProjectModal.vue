<script setup lang="ts">
// New project: buat project dari template dengan perintah resmi, output
// langsung di dialog, lalu project masuk ke Kova dengan port dan perintah
// start terdeteksi. Gagal di tengah: folder tidak dihapus.
import { computed, nextTick, onBeforeUnmount, ref, useTemplateRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { jobStatus, useScaffoldJob } from '@/composables/useScaffoldJob'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import UiModal from '@/components/ui/UiModal.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import { useProjectActions } from '@/composables/useProjectActions'
import { useToast } from '@/composables/useToast'
import { STARTER_KITS, TEMPLATES, templateInfo, type StarterKitId, type TemplateId } from '@/utils/newProject'

const emit = defineEmits<{ added: [id: string] }>()
const actions = useProjectActions()
const toast = useToast()

interface Runtimes { tool: string; mise: boolean; installed: string[]; uv: boolean }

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

// UX-10: job dimiliki useScaffoldJob, jadi Hide dan pindah layar tidak menghentikannya.
const job = useScaffoldJob()
const { output, step, failure, notes, created, cancelling, cancelled, cancelError } = job
type Phase = 'form' | 'running' | 'done' | 'failed' | 'cancelled'
const phase = computed<Phase>(() => (job.phase.value === 'idle' ? 'form' : job.phase.value))
const logEl = useTemplateRef<HTMLElement>('logEl')
watch(() => output.value.length, async () => {
  await nextTick()
  logEl.value?.scrollTo({ top: logEl.value.scrollHeight })
})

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
    if (!on || job.phase.value !== 'idle') return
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

onBeforeUnmount(() => clearTimeout(checkTimer))

async function create(): Promise<void> {
  if (!canCreate.value) return
  job.folder.value = target.value
  await job.run(name.value.trim(), {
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
}

/** Hide: dialog ditutup, job tetap berjalan; View details membukanya lagi. */
function hide(): void {
  job.hidden.value = true
  actions.creating.value = false
}

async function startCreated(): Promise<void> {
  const p = created.value
  if (!p) return
  close()
  await actions.start(p)
}

async function openFolder(): Promise<void> {
  const path = job.folder.value || target.value
  if (!path) return
  await invoke('project_open_in', { target: 'folder', path, projectId: null }).catch((e) => toast.error(String(e)))
}

function close(): void {
  if (phase.value === 'running') return hide()
  actions.creating.value = false
  if (phase.value === 'done') {
    if (created.value) emit('added', created.value.id)
    name.value = ''
  }
  job.dismiss()
}

function back(): void {
  job.dismiss()
  scheduleCheck()
}

const title = computed(() => {
  if (phase.value === 'running') return `Creating ${job.name.value}`
  if (phase.value === 'done') return `${created.value?.name ?? name.value.trim()} is ready`
  if (phase.value === 'failed') return 'The project was not created'
  if (phase.value === 'cancelled') return 'Creation cancelled'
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
        {{ jobStatus('running', step) }}
      </p>
      <UiBanner v-if="phase === 'running' && cancelError" tone="err" title="Cancel did not reach the job">{{ cancelError }}</UiBanner>
      <progress v-if="phase === 'running' && step" class="np-progress" :max="step.total" :value="step.index + 1" :aria-label="jobStatus('running', step)" />
      <UiBanner v-else-if="phase === 'failed'" tone="err" title="A command failed">{{ failure }}</UiBanner>
      <UiBanner v-else-if="phase === 'cancelled'" tone="warn" title="Creation cancelled">{{ failure }}</UiBanner>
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
        <UiButton size="md" :loading="cancelling || cancelled" :disabled="cancelling || cancelled" @click="job.cancel()">{{ cancelError ? 'Try cancel again' : 'Cancel' }}</UiButton>
        <UiButton variant="primary" size="md" @click="hide">Hide</UiButton>
      </template>
      <template v-else-if="phase === 'failed' || phase === 'cancelled'">
        <UiButton variant="quiet" size="md" @click="close">Close</UiButton>
        <UiButton size="md" @click="openFolder">Open folder</UiButton>
        <UiButton variant="primary" size="md" @click="back">Back</UiButton>
      </template>
      <template v-else>
        <UiButton variant="quiet" size="md" @click="close">Close</UiButton>
        <UiButton variant="primary" size="md" :disabled="!created?.command" @click="startCreated">Start</UiButton>
      </template>
    </template>
  </UiModal>
</template>

<style scoped src="./NewProjectModal.css"></style>
