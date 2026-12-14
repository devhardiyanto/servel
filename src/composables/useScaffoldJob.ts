// UX-10: job New project dimiliki modul ini, bukan dialog. Dialog boleh
// disembunyikan (Hide) atau layar Projects ditinggalkan; listener, langkah,
// output dan hasilnya tetap di sini sampai job selesai. Satu job menghasilkan
// paling banyak satu project. Event dari job lama diabaikan.
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { useConfig } from '@/composables/useConfig'
import type { Project } from '@/types/mise'

export type JobPhase = 'idle' | 'running' | 'done' | 'failed' | 'cancelled'

interface Created { path: string; suggestion: { name: string; port: number; detection: { label: string; command: string } }; notes: string[] }

const id = ref('')
const name = ref('')
/** Folder tujuan (dari `scaffold_check`) untuk Open folder setelah gagal. */
const folder = ref('')
const phase = ref<JobPhase>('idle')
const output = ref<{ line: string; kind: string }[]>([])
const step = ref<{ index: number; total: number; label: string } | null>(null)
const failure = ref('')
const notes = ref<string[]>([])
const created = ref<Project | null>(null)
const cancelling = ref(false)
/** Dialog disembunyikan saat job berjalan. */
const hidden = ref(false)
let offs: UnlistenFn[] = []
/** Job yang sudah menambahkan project (pengaman satu job satu project). */
const added = new Set<string>()
let notify: ((text: string, failed: boolean) => void) | null = null

function release(): void {
  for (const off of offs) off()
  offs = []
}

async function attach(job: string): Promise<void> {
  release()
  offs = await Promise.all([
    listen<{ job: string; line: string; kind: string }>('scaffold://output', ({ payload }) => {
      if (payload.job !== id.value) return
      output.value.push({ line: payload.line, kind: payload.kind })
      if (output.value.length > 2000) output.value.splice(0, output.value.length - 2000)
    }),
    listen<{ job: string; index: number; total: number; label: string }>('scaffold://step', ({ payload }) => {
      if (payload.job === id.value) step.value = payload
    }),
  ])
  // Job lain dimulai selama listener dipasang.
  if (id.value !== job) release()
}

/** Status singkat untuk baris progres di Projects. */
export function jobStatus(p: JobPhase, s: typeof step.value): string {
  if (p === 'done') return 'Project ready'
  if (p === 'failed') return 'Creation failed'
  if (p === 'cancelled') return 'Creation cancelled'
  return s ? `Step ${s.index + 1} of ${s.total} · ${s.label}` : 'Starting…'
}

/** `args` = argumen `scaffold_run` tanpa `job`. */
async function run(projectName: string, args: Record<string, unknown>): Promise<void> {
  if (phase.value === 'running') return
  const job = crypto.randomUUID()
  id.value = job
  name.value = projectName
  phase.value = 'running'
  output.value = []
  step.value = null
  failure.value = ''
  notes.value = []
  created.value = null
  cancelling.value = false
  try {
    await attach(job)
    const r = await invoke<Created>('scaffold_run', { job, ...args })
    if (id.value !== job || added.has(job)) return
    added.add(job)
    notes.value = r.notes ?? []
    created.value = await useConfig().addProject(r.path, {
      name: r.suggestion.name,
      kind: r.suggestion.detection.label || undefined,
      command: r.suggestion.detection.command,
      port: r.suggestion.port,
    })
    phase.value = 'done'
    if (hidden.value) notify?.(`${projectName} is ready in Projects`, false)
  } catch (e) {
    if (id.value !== job) return
    phase.value = cancelling.value ? 'cancelled' : 'failed'
    failure.value = cancelling.value ? 'Creation cancelled. The folder was kept.' : String(e)
    if (hidden.value) notify?.(phase.value === 'cancelled' ? `${projectName} was cancelled` : `${projectName} was not created`, true)
  } finally {
    if (id.value === job) release()
  }
}

async function cancel(): Promise<void> {
  if (phase.value !== 'running' || cancelling.value) return
  cancelling.value = true
  await invoke('scaffold_cancel', { job: id.value }).catch(() => {})
}

/** Tutup hasil yang sudah selesai; job berjalan tidak bisa ditutup, hanya disembunyikan. */
function dismiss(): void {
  if (phase.value === 'running') return
  phase.value = 'idle'
  hidden.value = false
}

export function useScaffoldJob() {
  return {
    id, name, folder, phase, output, step, failure, notes, created, cancelling, hidden,
    run, cancel, dismiss,
    /** App.vue: pemberitahuan saat job tersembunyi selesai. */
    onNotify(fn: (text: string, failed: boolean) => void) { notify = fn },
  }
}
