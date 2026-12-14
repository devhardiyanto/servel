import { ref } from 'vue'
import { listen } from '@tauri-apps/api/event'
import type { ServiceDef, ServiceStatus, ServiceUiState, ContainerMemStat } from '@/types/service'

interface ContainerStatusChangedPayload {
  service: string
  running: boolean
}

interface ServicesActionPayload {
  /** `stop`: satu service dihentikan dari popup tray. */
  action: 'start' | 'stop' | 'stop_all'
  services: string[]
}

export const definitions = ref<ServiceDef[]>([])
export const statuses = ref<ServiceStatus[]>([])
export const uiState = ref<Record<string, ServiceUiState>>({})
let listenerRegistered = false
let servicesActionListenerRegistered = false
let statsListenerRegistered = false

function deriveStatus(id: string): ServiceUiState['status'] {
  const entry = statuses.value.find((s) => s.id === id)
  if (!entry) return 'not_created'
  if (entry.running) return 'running'
  if (entry.state === 'exited' || entry.state === 'dead') return 'stopped'
  if (entry.state === 'paused') return 'stopped'
  return 'stopped'
}

export function initUiState(defs: ServiceDef[]): void {
  const next: Record<string, ServiceUiState> = {}
  for (const def of defs) {
    next[def.id] = {
      id: def.id,
      selected: uiState.value[def.id]?.selected ?? false,
      status: uiState.value[def.id]?.status ?? deriveStatus(def.id),
      memMb: uiState.value[def.id]?.memMb ?? null,
    }
  }
  uiState.value = next
}

export function syncStatuses(): void {
  for (const id of Object.keys(uiState.value)) {
    const current = uiState.value[id]
    const derived = deriveStatus(id)
    if (current.status !== 'starting' && current.status !== 'stopping') {
      // Pesan gagal disimpan sampai service berjalan atau dicoba lagi.
      uiState.value[id] = { ...current, status: derived, error: derived === 'running' ? undefined : current.error }
    }
  }
}

function applyStatusChange(id: string, running: boolean): void {
  const defExists = definitions.value.some((d) => d.id === id)
  if (!defExists) return

  const idx = statuses.value.findIndex((s) => s.id === id)
  if (idx >= 0) {
    statuses.value[idx] = { ...statuses.value[idx], running, state: running ? 'running' : 'exited' }
  } else {
    statuses.value.push({ id, containerName: definitions.value.find((d) => d.id === id)?.containerName ?? `servel_${id.replace(/-/g, '_')}`, running, state: running ? 'running' : 'exited', exitCode: running ? null : 0 })
  }

  // 'starting' bertahan sampai running=true; 'stopping' sampai running=false.
  const current = uiState.value[id]
  if (current) {
    const holdTransition =
      (current.status === 'starting' && !running) ||
      (current.status === 'stopping' && running)
    if (!holdTransition) {
      uiState.value[id] = {
        ...current,
        status: running ? 'running' : 'stopped',
        error: running ? undefined : current.error,
        // Container yang terlihat running → switch ON; stop tidak melepas pilihan.
        selected: running ? true : current.selected,
        memMb: running ? current.memMb : null,
      }
    }
  }
}

/** Kapan perintah start/stop terakhir untuk sebuah service selesai. */
export const settledAt: Record<string, number> = {}

/** Batas menunggu status transisi setelah perintahnya selesai. Start lebih
 * lama karena service baru dihitung running setelah siap menerima koneksi. */
export const SETTLE_LIMIT_MS = { starting: 120_000, stopping: 15_000 } as const

/** Perlu diterapkan: status transisi yang sudah mencapai tujuannya, status
 * transisi yang perintahnya sudah lama selesai tetapi kenyataannya berbeda
 * (jaring pengaman), atau status tetap yang berbeda dari kenyataan. */
export function needsUpdate(
  status: ServiceUiState['status'] | undefined,
  running: boolean,
  settledFor: number | null = null,
): boolean {
  if (status === undefined) return false
  if (status === 'starting') return running || (settledFor !== null && settledFor > SETTLE_LIMIT_MS.starting)
  if (status === 'stopping') return !running || (settledFor !== null && settledFor > SETTLE_LIMIT_MS.stopping)
  return running ? status !== 'running' : status === 'running'
}

/** Paksa status mengikuti kenyataan (abaikan penahan transisi). */
function forceStatus(id: string, running: boolean): void {
  const current = uiState.value[id]
  if (!current) return
  uiState.value[id] = { ...current, status: running ? 'running' : 'stopped' }
  applyStatusChange(id, running)
}

export async function registerListener(): Promise<void> {
  if (listenerRegistered) return
  listenerRegistered = true
  await listen<ContainerStatusChangedPayload>('container-status-changed', (e) => {
    applyStatusChange(e.payload.service, e.payload.running)
  })
  // Snapshot tiap putaran polling: menyelesaikan "starting"/"stopping"
  // walau perubahannya terjadi di antara dua putaran (toggle cepat).
  await listen<Record<string, boolean>>('container-status-snapshot', (e) => {
    const now = Date.now()
    for (const [id, running] of Object.entries(e.payload)) {
      const status = uiState.value[id]?.status
      const settledFor = settledAt[id] !== undefined ? now - settledAt[id] : null
      if (!needsUpdate(status, running, settledFor)) continue
      const reachedTarget = (status === 'starting' && running) || (status === 'stopping' && !running)
      if ((status === 'starting' || status === 'stopping') && !reachedTarget) forceStatus(id, running)
      else applyStatusChange(id, running)
    }
    // Service yang tidak ada di snapshot (belum pernah dibuat) = tidak berjalan.
    for (const [id, entry] of Object.entries(uiState.value)) {
      if (!(id in e.payload) && entry.status === 'stopping') applyStatusChange(id, false)
    }
  })
}

/** Waktu snapshot RAM terakhir (untuk tooltip "Measured at …"). */
export const statsAt = ref<number | null>(null)

export async function registerStatsListener(): Promise<void> {
  if (statsListenerRegistered) return
  statsListenerRegistered = true
  await listen<ContainerMemStat[]>('container-stats-changed', (e) => {
    const payload = e.payload
    statsAt.value = Date.now()
    const idsInPayload = new Set<string>()
    for (const stat of payload) {
      idsInPayload.add(stat.id)
      const current = uiState.value[stat.id]
      if (current) {
        uiState.value[stat.id] = { ...current, memMb: stat.memMb }
      }
    }
    // Absent dari payload = stopped / no data → fallback ke estimate.
    for (const id of Object.keys(uiState.value)) {
      if (!idsInPayload.has(id)) {
        const current = uiState.value[id]
        if (current && current.memMb !== null) {
          uiState.value[id] = { ...current, memMb: null }
        }
      }
    }
  })
}

export async function registerServicesActionListener(): Promise<void> {
  if (servicesActionListenerRegistered) return
  servicesActionListenerRegistered = true
  await listen<ServicesActionPayload>('services-action', (e) => {
    const { action, services } = e.payload
    const transitionalStatus = action === 'start' ? 'starting' : 'stopping'
    for (const id of services) {
      const current = uiState.value[id]
      // Hanya set transitional jika service tidak sedang dalam transitional state
      // yang dipicu UI — hindari double-set dari tray + UI toggle bersamaan.
      if (current && current.status !== 'starting' && current.status !== 'stopping') {
        uiState.value[id] = { ...current, status: transitionalStatus }
        delete settledAt[id]
      }
    }
  })
}
