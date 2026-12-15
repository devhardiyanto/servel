// Job New project hidup di modul ini, bukan dialog. Event dari job lama diabaikan.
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
/** Cancel dikonfirmasi backend; hanya dengan ini hasil gagal dilaporkan sebagai cancelled. */
const cancelled = ref(false)
/** Cancel gagal terkirim; tombol Cancel bisa dicoba lagi. */
const cancelError = ref('')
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

/** Pasang listener satu per satu; bila satu gagal, yang sudah terpasang dilepas. */
async function attach(job: string): Promise<void> {
  release()
  try {
    offs.push(await listen<{ job: string; line: string; kind: string }>('scaffold://output', ({ payload }) => {
      if (payload.job !== id.value) return
      output.value.push({ line: payload.line, kind: payload.kind })
      if (output.value.length > 2000) output.value.splice(0, output.value.length - 2000)
    }))
    offs.push(await listen<{ job: string; index: number; total: number; label: string }>('scaffold://step', ({ payload }) => {
      if (payload.job === id.value) step.value = payload
    }))
  } catch (e) {
    release()
    throw e
  }
  // Job lain dimulai selama listener dipasang.
  if (id.value !== job) release()
}

function finishCancelled(projectName: string, detail: string): void {
  phase.value = 'cancelled'
  failure.value = detail
  if (hidden.value) notify?.(`${projectName} was cancelled`, true)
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
  cancelled.value = false
  cancelError.value = ''
  try {
    await attach(job)
    // Cancel ditekan selama listener dipasang: scaffold_run tidak dijalankan.
    if (cancelled.value || cancelling.value) {
      if (id.value === job) finishCancelled(projectName, 'Nothing was created.')
      return
    }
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
    if (cancelled.value) return finishCancelled(projectName, 'The folder was kept. Kova does not start it again by itself.')
    phase.value = 'failed'
    failure.value = String(e)
    if (hidden.value) notify?.(`${projectName} was not created`, true)
  } finally {
    if (id.value === job) release()
  }
}

/** Gagal terkirim = job tetap berjalan, pesan tampil, Cancel bisa dicoba lagi. */
async function cancel(): Promise<void> {
  if (phase.value !== 'running' || cancelling.value || cancelled.value) return
  cancelling.value = true
  cancelError.value = ''
  try {
    await invoke('scaffold_cancel', { job: id.value })
    cancelled.value = true
  } catch (e) {
    cancelError.value = `Could not cancel. The job is still running. ${String(e)}`
  } finally {
    cancelling.value = false
  }
}

/** Tutup hasil yang sudah selesai; job berjalan tidak bisa ditutup, hanya disembunyikan. */
function dismiss(): void {
  if (phase.value === 'running') return
  phase.value = 'idle'
  hidden.value = false
}

export function useScaffoldJob() {
  return {
    id, name, folder, phase, output, step, failure, notes, created, cancelling, cancelled, cancelError, hidden,
    run, cancel, dismiss,
    /** App.vue: pemberitahuan saat job tersembunyi selesai. */
    onNotify(fn: (text: string, failed: boolean) => void) { notify = fn },
  }
}
