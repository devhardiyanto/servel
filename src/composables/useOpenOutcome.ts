// UX-08 / UX-11: hasil Open yang gagal per project. Dibagi (singleton) supaya
// Projects, panel detail dan Open dari tray menampilkan tahap yang sama.
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type { Project } from '@/types/mise'
import type { OpenOutcome, OpenServiceFailure } from '@/utils/openOutcome'

const outcomes = ref<Record<string, OpenOutcome>>({})
let unlisten: UnlistenFn | null = null

function set(o: OpenOutcome): void {
  outcomes.value = { ...outcomes.value, [o.projectId]: o }
}

function clear(id: string): void {
  if (!outcomes.value[id]) return
  const next = { ...outcomes.value }
  delete next[id]
  outcomes.value = next
}

/**
 * Langkah service sebelum dev server. `null` = siap atau tidak ada service
 * profil. Galat IPC dilaporkan sebagai kegagalan service, bukan dilewati,
 * supaya browser tidak dibuka tanpa database.
 */
async function prepareServices(p: Project): Promise<OpenServiceFailure | null> {
  if (!p.startServices || !p.profileId) return null
  try {
    return (await invoke<OpenServiceFailure | null>('site_open_services', { project: p })) ?? null
  } catch {
    return { serviceId: '', serviceName: 'Services', port: null, suggestion: null, cause: 'The profile services could not be checked. View log for details.' }
  }
}

/** Setelah port service diganti: tawarkan Retry, env tidak diubah otomatis. */
function serviceMoved(id: string, port: number): void {
  const o = outcomes.value[id]
  if (!o?.service) return
  set({
    ...o,
    cause: `${o.service.serviceName} now uses port ${port}. Retry to open the project.`,
    service: { ...o.service, port, suggestion: null },
    fixed: true,
  })
}

/** Jendela utama: terima hasil Open dari tray (event Rust). */
async function listenTray(): Promise<void> {
  if (unlisten) return
  unlisten = await listen<OpenOutcome>('project-open-outcome', (e) => set(e.payload))
}

export function useOpenOutcome() {
  return { outcomes, set, clear, prepareServices, serviceMoved, listenTray }
}
