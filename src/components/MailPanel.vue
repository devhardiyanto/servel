<script setup lang="ts">
// Tab Mail: pesan Mailpit milik project ini. Kova mengisi MAIL_* ke dev
// server dengan username SMTP = penanda project; Mailpit memberi tag dari
// username itu. Semua panggilan ke Mailpit lewat Rust (CSP).
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { openUrl } from '@tauri-apps/plugin-opener'
import UiButton from '@/components/ui/UiButton.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiModal from '@/components/ui/UiModal.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import { useConfig } from '@/composables/useConfig'
import { useServices } from '@/composables/useServices'
import type { Project } from '@/types/mise'
import {
  formatAddress,
  formatAddresses,
  formatSize,
  safeSrcdoc,
  type MailMessage,
  type MailSummary,
} from '@/utils/mail'

const props = defineProps<{ project: Project; running: boolean }>()
const { updateProject } = useConfig()
const services = useServices()

interface MailStatus {
  available: boolean
  running: boolean
  /** null = Mailpit belum menjawab. */
  tagged: boolean | null
  smtpPort: number | null
  webPort: number | null
  tag: string
  on: boolean
}

const status = ref<MailStatus | null>(null)
const messages = ref<MailSummary[]>([])
const total = ref(0)
const loading = ref(false)
const error = ref('')
const showAll = ref(false)
const selected = ref<MailMessage | null>(null)
const opening = ref('')
const view = ref<'html' | 'text'>('html')
const busy = ref(false)
const changedWhileRunning = ref(false)

const on = computed(() => props.project.mail !== false)
const mailpitState = computed(() => services.uiState.value.mailpit?.status)

async function refresh(): Promise<void> {
  error.value = ''
  try {
    status.value = await invoke<MailStatus>('mail_status', { projectId: props.project.id })
  } catch (e) {
    error.value = String(e)
    return
  }
  if (!status.value.running) {
    messages.value = []
    total.value = 0
    return
  }
  loading.value = true
  try {
    const r = await invoke<{ messages?: MailSummary[]; total?: number; messages_count?: number }>('mail_list', {
      projectId: props.project.id,
      // Tanpa tag tidak ada yang cocok dengan pencarian per project.
      all: showAll.value || status.value.tagged === false,
      start: 0,
    })
    messages.value = r.messages ?? []
    total.value = r.messages_count ?? r.total ?? messages.value.length
  } catch (e) {
    error.value = String(e)
  } finally {
    loading.value = false
  }
}

async function open(m: MailSummary): Promise<void> {
  opening.value = m.ID
  error.value = ''
  try {
    selected.value = await invoke<MailMessage>('mail_message', { id: m.ID })
    view.value = selected.value.HTML ? 'html' : 'text'
  } catch (e) {
    error.value = String(e)
  } finally {
    opening.value = ''
  }
}

async function clear(): Promise<void> {
  busy.value = true
  try {
    await invoke('mail_clear', { projectId: props.project.id })
    selected.value = null
    await refresh()
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function startMailpit(): Promise<void> {
  busy.value = true
  error.value = ''
  try {
    const sel = services.selectedIds.value
    if (!sel.includes('mailpit')) services.setSelectedIds([...sel, 'mailpit'])
    const r = await services.start(['mailpit'])
    if (r.kind === 'failed') error.value = r.error
    if (r.kind === 'port-conflict') error.value = 'A Mailpit port is used by another program. Open Services to fix it.'
  } finally {
    busy.value = false
  }
}

// Env Mailpit hanya dibaca saat container dibuat, jadi restart tidak cukup.
const confirmRecreate = ref(false)
const recreating = ref(false)
const recreateError = ref('')
async function recreateMailpit(): Promise<void> {
  confirmRecreate.value = false
  recreating.value = true
  recreateError.value = ''
  try {
    await invoke('service_recreate', { id: 'mailpit' })
    // SMTP baru menjawab beberapa detik setelah container menyala.
    const until = Date.now() + 30_000
    do {
      await new Promise((r) => setTimeout(r, 1000))
      await refresh()
    } while (!disposed && status.value?.tagged == null && Date.now() < until)
    if (status.value?.tagged) changedWhileRunning.value = props.running
    else recreateError.value = 'Mailpit was created again but still cannot sort mail per project. Its log in Services shows why.'
  } catch (e) {
    recreateError.value = `Could not recreate Mailpit: ${String(e)}`
  } finally {
    recreating.value = false
  }
}

async function toggleProject(): Promise<void> {
  try {
    await updateProject(props.project.id, { mail: on.value ? false : null })
    changedWhileRunning.value = props.running
  } catch (e) {
    error.value = `Could not save: ${String(e)}`
  }
}

async function openMailpit(id?: string): Promise<void> {
  const port = status.value?.webPort
  if (!port) return
  await openUrl(`http://localhost:${port}/${id ? `view/${id}` : ''}`).catch(() => {})
}

function when(iso: string | undefined): string {
  if (!iso) return ''
  const d = new Date(iso)
  return Number.isNaN(d.getTime()) ? '' : d.toLocaleString([], { hour12: false })
}

const srcdoc = computed(() => (selected.value?.HTML ? safeSrcdoc(selected.value.HTML) : ''))
const viewOptions = computed(() => [
  { value: 'html', label: 'HTML', disabled: !selected.value?.HTML },
  { value: 'text', label: 'Text' },
])

let disposed = false
let timer: ReturnType<typeof setInterval> | undefined
onMounted(() => {
  void refresh()
  // Pesan baru muncul tanpa tombol Refresh selama tab terbuka.
  timer = setInterval(() => { if (!selected.value && !document.hidden && !recreating.value) void refresh() }, 5000)
})
onBeforeUnmount(() => {
  disposed = true
  clearInterval(timer)
})
watch(() => props.project.id, () => {
  selected.value = null
  showAll.value = false
  changedWhileRunning.value = false
  void refresh()
})
watch(showAll, () => void refresh())
watch(mailpitState, (s, old) => { if (s !== old && (s === 'running' || s === 'stopped')) void refresh() })
watch(() => props.running, (r) => { if (!r) changedWhileRunning.value = false })
</script>

<template>
  <div class="mp">
    <div class="mp-switch">
      <UiToggle size="sm" label="Send this project's mail to Mailpit" :on="on" @click="toggleProject" />
      <span>Send this project's mail to Mailpit</span>
      <span v-if="changedWhileRunning" class="mp-hint">Restart {{ project.name }} to apply.</span>
    </div>

    <p v-if="error" class="mp-err" role="alert">{{ error }}</p>
    <p v-if="recreateError && status?.tagged !== true" class="mp-err" role="alert">{{ recreateError }}</p>

    <p v-if="!status" class="mp-dim">Checking Mailpit…</p>
    <UiBanner v-else-if="recreating" tone="info" title="Recreating Mailpit">
      Kova is creating the container again with its own settings.
    </UiBanner>
    <UiBanner v-else-if="!status.available" tone="info" title="Mailpit is not in Services">
      Mail per project needs the Mailpit service.
    </UiBanner>
    <UiBanner v-else-if="!status.running" tone="info" title="Mailpit is not running">
      Start Mailpit, then restart {{ project.name }}. Kova points its mail settings at Mailpit without changing .env.
      <template #actions>
        <UiButton variant="accent" :loading="busy" @click="startMailpit">Start Mailpit</UiButton>
      </template>
    </UiBanner>
    <template v-else>
      <UiBanner v-if="status.tagged === false" tone="warn" title="Mailpit cannot sort mail per project yet">
        Its container was created without Kova's settings, and a restart does not add them. Recreate it once, then restart {{ project.name }}. Until then all mail is shown.
        <template #actions>
          <UiButton @click="confirmRecreate = true">Recreate Mailpit</UiButton>
        </template>
      </UiBanner>

      <template v-if="selected">
        <div class="mp-bar">
          <UiButton variant="quiet" @click="selected = null">Back to the list</UiButton>
          <span class="mp-sp"></span>
          <UiSegmented v-model="view" :options="viewOptions" label="Show the message as" />
          <UiButton @click="openMailpit(selected.ID)"><UiIcon name="external" />Open in Mailpit</UiButton>
        </div>
        <article class="mp-msg" :aria-label="selected.Subject || 'Message'">
          <h3 class="mp-subject">{{ selected.Subject || '(no subject)' }}</h3>
          <dl class="mp-head">
            <dt>From</dt><dd>{{ formatAddress(selected.From) }}</dd>
            <dt>To</dt><dd>{{ formatAddresses(selected.To) }}</dd>
            <template v-if="selected.Cc?.length"><dt>Cc</dt><dd>{{ formatAddresses(selected.Cc) }}</dd></template>
            <dt>Date</dt><dd>{{ when(selected.Date) }}</dd>
          </dl>
          <iframe
            v-if="view === 'html' && selected.HTML"
            class="mp-frame"
            sandbox=""
            referrerpolicy="no-referrer"
            :srcdoc="srcdoc"
            title="Message content"
          ></iframe>
          <pre v-else class="mp-text">{{ selected.Text || 'This message has no text part.' }}</pre>
          <p v-if="view === 'html' && selected.HTML" class="mp-dim">Images and links from the internet are blocked here. Open in Mailpit to see them.</p>
          <section v-if="selected.Attachments?.length" class="mp-att">
            <h4 class="mp-label">Attachments</h4>
            <ul>
              <li v-for="a in selected.Attachments" :key="a.PartID">
                <span class="mp-mono">{{ a.FileName || a.PartID }}</span>
                <span class="mp-dim">{{ a.ContentType }} · {{ formatSize(a.Size) }}</span>
              </li>
            </ul>
            <p class="mp-dim">Download attachments from Mailpit.</p>
          </section>
        </article>
      </template>

      <template v-else>
        <div class="mp-bar">
          <span class="mp-state" role="status">
            {{ loading && !messages.length ? 'Loading…' : `${total} ${total === 1 ? 'message' : 'messages'}${showAll || !status.tagged ? ' in Mailpit' : ` for ${project.name}`}` }}
          </span>
          <UiButton v-if="status.tagged" variant="quiet" :aria-pressed="showAll" @click="showAll = !showAll">{{ showAll ? `Only ${project.name}` : 'Show all mail' }}</UiButton>
          <UiButton :disabled="loading" @click="refresh"><UiIcon name="restart" />Refresh</UiButton>
          <UiButton v-if="status.tagged && !showAll" :disabled="!messages.length || busy" @click="clear">Clear</UiButton>
          <UiButton @click="openMailpit()"><UiIcon name="external" />Mailpit</UiButton>
        </div>
        <p v-if="!messages.length && !loading" class="mp-empty">
          No mail yet. Send one from {{ project.name }}; it shows up here.
          <template v-if="status.tagged && !showAll"> Mail sent before Kova set this up is under Show all mail.</template>
        </p>
        <ul v-else class="mp-list">
          <li v-for="m in messages" :key="m.ID">
            <button type="button" class="mp-row" :class="{ 'mp-row--unread': !m.Read }" :disabled="opening === m.ID" @click="open(m)">
              <span class="mp-row-top">
                <span class="mp-row-subject">{{ m.Subject || '(no subject)' }}</span>
                <span class="mp-dim">{{ when(m.Created) }}</span>
              </span>
              <span class="mp-row-meta">
                <span>{{ formatAddress(m.From) }} → {{ formatAddresses(m.To) }}</span>
                <span v-if="m.Attachments" class="mp-dim">{{ m.Attachments }} {{ m.Attachments === 1 ? 'attachment' : 'attachments' }}</span>
              </span>
              <span v-if="m.Snippet" class="mp-snippet">{{ m.Snippet }}</span>
            </button>
          </li>
        </ul>
      </template>
    </template>

    <UiModal :open="confirmRecreate" title="Recreate Mailpit?" size="sm" danger @close="confirmRecreate = false">
      <p>
        Kova removes the Mailpit container and creates it again with its own settings.
        {{ total ? `All mail in Mailpit is deleted, for every project (${total.toLocaleString('en-US')} now).` : 'Mailpit has no mail now. Any mail that arrives before then is deleted.' }}
      </p>
      <template #footer>
        <UiButton variant="quiet" size="md" data-autofocus @click="confirmRecreate = false">Cancel</UiButton>
        <UiButton variant="danger" size="md" @click="recreateMailpit">Recreate Mailpit</UiButton>
      </template>
    </UiModal>
  </div>
</template>

<style scoped>
.mp { display: flex; flex-direction: column; gap: var(--space-3); min-width: 0; font-size: var(--text-sm); }
.mp-switch { display: flex; gap: var(--space-2); align-items: center; font-size: var(--text-xs); color: var(--muted); flex-wrap: wrap; }
.mp-hint { color: var(--amber); }
.mp-bar { display: flex; gap: var(--space-2); align-items: center; flex-wrap: wrap; }
.mp-state { margin-right: auto; font-size: var(--text-xs); color: var(--muted); }
.mp-sp { flex: 1; }
.mp-err { margin: 0; color: var(--red); font-size: var(--text-xs); }
.mp-dim { margin: 0; color: var(--faint); font-size: var(--text-xs); }
.mp-empty { margin: 0; color: var(--muted); }
.mp-mono { font-family: var(--font-mono); font-size: var(--text-xs); }
.mp-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-1); }
.mp-row {
  width: 100%;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 8px 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius-xs);
  background: var(--bg-sunken);
  color: var(--text);
  font: inherit;
  text-align: left;
  cursor: pointer;
  min-width: 0;
}
.mp-row:hover:not(:disabled) { border-color: var(--border-strong); }
.mp-row:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
.mp-row-top, .mp-row-meta { display: flex; gap: var(--space-2); align-items: baseline; justify-content: space-between; min-width: 0; }
.mp-row-subject { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.mp-row--unread .mp-row-subject { font-weight: 600; }
.mp-row-meta { color: var(--muted); font-size: var(--text-xs); }
.mp-row-meta > span:first-child { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.mp-snippet { color: var(--faint); font-size: var(--text-xs); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.mp-msg { display: flex; flex-direction: column; gap: var(--space-3); min-width: 0; }
.mp-subject { margin: 0; font-size: var(--text-md); font-weight: 600; overflow-wrap: anywhere; }
.mp-head { display: grid; grid-template-columns: 48px minmax(0, 1fr); gap: 2px var(--space-3); margin: 0; font-size: var(--text-xs); }
.mp-head dt { color: var(--muted); }
.mp-head dd { margin: 0; overflow-wrap: anywhere; }
.mp-frame { width: 100%; height: 420px; border: 1px solid var(--border); border-radius: var(--radius-xs); }
.mp-text { margin: 0; padding: 8px 10px; border: 1px solid var(--border); border-radius: var(--radius-xs); background: var(--bg-sunken); font-family: var(--font-mono); font-size: var(--text-xs); line-height: 1.5; white-space: pre-wrap; overflow-wrap: anywhere; max-height: 420px; overflow: auto; }
.mp-att ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
.mp-att li { display: flex; gap: var(--space-2); align-items: baseline; }
.mp-label { margin: 0 0 var(--space-1); font-size: var(--text-xs); font-weight: 500; color: var(--muted); }
</style>
