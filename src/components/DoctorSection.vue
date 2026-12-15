<script setup lang="ts">
// Project Doctor (fitur B): pemeriksaan cepat setelah clone, pindah branch,
// atau git pull, dengan perbaikan satu klik. File project hanya diubah lewat
// tombol perbaikan; keluaran perintah masuk ke Logs project.
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import UiButton from '@/components/ui/UiButton.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import { useConfig } from '@/composables/useConfig'
import { useToast } from '@/composables/useToast'
import { addMissingEnv } from '@/utils/envMerge'
import type { Project } from '@/types/mise'

const props = defineProps<{ project: Project }>()
const emit = defineEmits<{ logs: []; environment: [] }>()
const toast = useToast()

interface Finding {
  id: string
  severity: 'error' | 'warn' | 'info'
  title: string
  detail: string
  fix: { id: string; label: string } | null
}
interface Report { unsupported: string | null; findings: Finding[]; migrationsNote: string | null; busy: boolean }

const report = ref<Report | null>(null)
const checking = ref(false)
const fixing = ref<string | null>(null)
const error = ref('')
const errors = computed(() => report.value?.findings.filter((f) => f.severity === 'error').length ?? 0)

/** Alasan pemeriksaan terakhir jalan sendiri, mis. "composer.lock changed · 10:58". */
const autoReason = ref('')

interface LockStamp { stamp: string; files: string[] }
const watchLocks = computed(() => props.project.healthOnLockChange !== false)
const lockFilesText = computed(() => {
  const f = lockFiles.value
  if (!f.length) return 'composer.lock or package-lock.json'
  return f.length === 1 ? f[0] : `${f.slice(0, -1).join(', ')} or ${f[f.length - 1]}`
})
const lockFiles = ref<string[]>([])

// Stempel terakhir yang sudah diperiksa, per project, di browser storage:
// hanya kenyamanan, bila hilang pemeriksaan biasa tetap jalan saat dibuka.
function storedStamp(id: string): string | null {
  try {
    return localStorage.getItem(`kova.lockStamp.${id}`)
  } catch {
    return null
  }
}
function storeStamp(id: string, stamp: string): void {
  try {
    localStorage.setItem(`kova.lockStamp.${id}`, stamp)
  } catch {
    /* storage diblokir: abaikan */
  }
}

/** Lockfile berubah sejak pemeriksaan terakhir: jalankan Health check sendiri. */
async function pollLocks(first: boolean): Promise<void> {
  const id = props.project.id
  let s: LockStamp
  try {
    s = await invoke<LockStamp>('doctor_lock_stamp', { projectId: id })
  } catch {
    return
  }
  if (id !== props.project.id) return
  lockFiles.value = s.files
  const prev = storedStamp(id)
  storeStamp(id, s.stamp)
  if (first || prev === null || prev === s.stamp || !watchLocks.value || checking.value || fixing.value) return
  const time = new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
  autoReason.value = `ran because ${s.files.length === 1 ? s.files[0] : 'a lockfile'} changed · ${time}`
  await check(true)
}

async function check(auto = false): Promise<void> {
  if (!auto) autoReason.value = ''
  checking.value = true
  error.value = ''
  try {
    report.value = await invoke<Report>('doctor_check', { projectId: props.project.id })
  } catch (e) {
    error.value = String(e)
  } finally {
    checking.value = false
  }
}
watch(() => [props.project.id, props.project.path], async () => {
  report.value = null
  autoReason.value = ''
  // Dibuka setelah lockfile berubah (mis. git pull saat panel tertutup): sebut sebabnya.
  const prev = storedStamp(props.project.id)
  await pollLocks(true)
  const now = storedStamp(props.project.id)
  if (prev !== null && now !== null && prev !== now && watchLocks.value) {
    autoReason.value = 'ran because a lockfile changed since the last check'
  }
  void check(!!autoReason.value)
}, { immediate: true })

const LOCK_POLL_MS = 10_000
const lockTimer = window.setInterval(() => void pollLocks(false), LOCK_POLL_MS)
onBeforeUnmount(() => window.clearInterval(lockTimer))

const { updateProject } = useConfig()
async function toggleWatch(): Promise<void> {
  try {
    await updateProject(props.project.id, { healthOnLockChange: watchLocks.value ? false : null })
  } catch (e) {
    error.value = `Could not save: ${String(e)}`
  }
}

// Key dari .env.example masuk ke env Default Kova (tab Environment); nilai yang
// sudah ada di Default tidak ditimpa. File .env tidak diubah.
async function addMissingKeys(): Promise<void> {
  const add = await invoke<[string, string][]>('doctor_env_missing', { projectId: props.project.id })
  const { env, added: n } = addMissingEnv(props.project.env, add)
  if (!n) { toast.show('Nothing to add.'); return }
  await updateProject(props.project.id, { env })
  toast.show(`Added ${n} key${n === 1 ? '' : 's'} to the Default environment.`, { action: { label: 'Show', run: () => emit('environment') }, timed: true })
}

async function runFix(f: Finding): Promise<void> {
  if (!f.fix) return
  fixing.value = f.fix.id
  error.value = ''
  try {
    if (f.fix.id === 'env_keys') await addMissingKeys()
    else toast.show(await invoke<string>('doctor_fix', { projectId: props.project.id, fixId: f.fix.id }))
  } catch (e) {
    error.value = String(e)
  } finally {
    fixing.value = null
    await check()
  }
}

const sevLabel: Record<Finding['severity'], string> = { error: 'Problem', warn: 'Warning', info: 'Note' }
</script>

<template>
  <section class="doc" aria-labelledby="doc-title">
    <div class="doc-head">
      <h3 id="doc-title" class="doc-label">Health check</h3>
      <span v-if="report && !report.unsupported && !checking" class="doc-sum" role="status">
        {{ report.findings.length ? `${report.findings.length} to look at${errors ? `, ${errors} blocking` : ''}` : 'All good' }}
      </span>
      <span v-else-if="checking" class="doc-sum" role="status">Checking…</span>
      <UiButton size="sm" variant="quiet" :disabled="checking || !!fixing" @click="check()">Check again</UiButton>
    </div>
    <p v-if="autoReason && !report?.unsupported" class="doc-dim doc-auto">Health check {{ autoReason }}. Kova checked the project without changing anything.</p>
    <p v-if="report?.unsupported" class="doc-dim">{{ report.unsupported }}</p>
    <template v-else-if="report">
      <p v-if="!report.findings.length" class="doc-dim">.env, dependencies{{ report.migrationsNote ? '' : ', migrations' }} and links match the code.</p>
      <ul v-else class="doc-list">
        <li v-for="f in report.findings" :key="f.id" class="doc-item" :class="`doc-item--${f.severity}`">
          <span class="doc-sev" :aria-label="sevLabel[f.severity]">
            <svg viewBox="0 0 16 16" aria-hidden="true">
              <path v-if="f.severity === 'error'" d="M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM6 6l4 4M10 6l-4 4" />
              <path v-else-if="f.severity === 'warn'" d="M8 2.5L14 13H2zM8 6.5v3M8 11.5h.01" />
              <path v-else d="M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM8 7.5v3.5M8 5h.01" />
            </svg>
          </span>
          <div class="doc-text">
            <span class="doc-title">{{ f.title }}</span>
            <span class="doc-dim">{{ f.detail }}</span>
          </div>
          <UiButton v-if="f.fix" size="sm" :loading="fixing === f.fix.id" :disabled="!!fixing && fixing !== f.fix.id" @click="runFix(f)">{{ f.fix.label }}</UiButton>
        </li>
      </ul>
      <p v-if="report.migrationsNote" class="doc-dim">{{ report.migrationsNote }}</p>
      <p v-if="fixing" class="doc-dim">Running… output goes to <button type="button" class="doc-link" @click="emit('logs')">Logs</button>.</p>
      <div v-if="lockFiles.length" class="doc-watch">
        <UiToggle size="sm" :label="`Run Health check when ${lockFilesText} changes`" :on="watchLocks" @click="toggleWatch" />
        <span>Run Health check when {{ lockFilesText }} changes</span>
      </div>
    </template>
    <p v-if="error" class="doc-err" role="alert">{{ error }}</p>
  </section>
</template>

<style scoped>
.doc { display: flex; flex-direction: column; gap: var(--space-2); }
.doc-head { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; }
.doc-label { margin: 0; font-size: var(--text-xs); font-weight: 500; color: var(--muted); }
.doc-sum { font-size: var(--text-xs); color: var(--faint); margin-right: auto; }
.doc-dim { margin: 0; color: var(--faint); font-size: var(--text-xs); }
.doc-err { margin: 0; color: var(--red); font-size: var(--text-xs); }
.doc-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-2); }
.doc-item { display: grid; grid-template-columns: 16px minmax(0, 1fr) auto; gap: var(--space-2); align-items: start; padding: 8px 10px; border: 1px solid var(--border); border-radius: var(--radius-xs); background: var(--bg-sunken); }
.doc-text { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.doc-title { font-size: var(--text-sm); color: var(--text); overflow-wrap: anywhere; }
.doc-sev { display: inline-flex; padding-top: 2px; }
.doc-sev svg { width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round; }
.doc-item--error .doc-sev { color: var(--red); }
.doc-item--warn .doc-sev { color: var(--amber); }
.doc-item--info .doc-sev { color: var(--muted); }
.doc-link { border: 0; background: none; padding: 0; color: var(--accent); font: inherit; cursor: pointer; }
.doc-link:hover { text-decoration: underline; }
.doc-link:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
@container pd (max-width: 400px) {
  .doc-item { grid-template-columns: 16px minmax(0, 1fr); }
  .doc-item :deep(.ui-btn) { grid-column: 2; justify-self: start; }
}
.doc-watch { display: flex; gap: var(--space-2); align-items: center; font-size: var(--text-xs); color: var(--muted); }
.doc-auto { color: var(--muted); }
</style>
