import { ref, computed, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useTauri } from './useTauri'
import { useConfig } from './useConfig'
import { useLogs } from './useLogs'
import type { ServiceDef, ServiceStatus, PortConflict } from '@/types/service'

import {
  definitions, statuses, uiState, settledAt, initUiState, syncStatuses,
  registerListener, registerStatsListener, registerServicesActionListener,
} from './serviceStatus'
export { SETTLE_LIMIT_MS, needsUpdate, statsAt } from './serviceStatus'

/**
 * Hasil `start()`. `start()` bisa batal tanpa menjalankan apa pun (pilihan
 * kosong, konflik port); pemanggil seperti auto-start memeriksa hasil ini
 * sebelum mencatat "started".
 */
export type StartOutcome =
  | { kind: 'started'; ids: string[] }
  | { kind: 'already-running' }
  | { kind: 'nothing-selected' }
  | { kind: 'port-conflict'; ids: string[] }
  | { kind: 'failed'; error: string }

const serviceError = ref<string | null>(null)
const portConflicts = ref<PortConflict[]>([])
let loadPromise: Promise<void> | null = null
let persistWatchRegistered = false

function setSelectedIds(ids: string[]): void {
  for (const id of Object.keys(uiState.value)) {
    const entry = uiState.value[id]
    if (entry) {
      uiState.value[id] = { ...entry, selected: ids.includes(id) }
    }
  }
}

// Rekonsiliasi: container yang sedang running → switch ON, di-OR dengan saved
// selection. Hanya mengubah flag `selected` (untuk tampilan + persist); TIDAK
// memicu start/stop. Panggil SETELAH config loaded + setSelectedIds.
function reconcileSelectedWithRunning(): void {
  for (const id of Object.keys(uiState.value)) {
    const entry = uiState.value[id]
    if (!entry) continue
    if (!entry.selected && entry.status === 'running') {
      uiState.value[id] = { ...entry, selected: true }
    }
  }
}

function registerPersistWatch(): void {
  if (persistWatchRegistered) return
  persistWatchRegistered = true

  const selectedIds = computed(() =>
    Object.values(uiState.value)
      .filter((s) => s.selected)
      .map((s) => s.id),
  )

  let debounceTimer: ReturnType<typeof setTimeout> | null = null
  watch(selectedIds, (newIds) => {
    // Guard: jangan persist sebelum config selesai di-load,
    // kalau tidak watch awal (selectedIds = []) akan menimpa saved selection di disk.
    if (!useConfig().loaded.value) return
    if (debounceTimer !== null) clearTimeout(debounceTimer)
    debounceTimer = setTimeout(() => {
      debounceTimer = null
      useConfig().updateSelectedServices(newIds)
    }, 500)
  })
}

export function useServices() {
  const { call } = useTauri()

  const coreServices = computed(() => definitions.value.filter((d) => d.category === 'core'))
  const additionalServices = computed(() => definitions.value.filter((d) => d.category === 'additional'))
  const customServices = computed(() => definitions.value.filter((d) => d.category === 'custom'))

  const selectedIds = computed(() =>
    Object.values(uiState.value)
      .filter((s) => s.selected)
      .map((s) => s.id),
  )

  const runningIds = computed(() =>
    Object.values(uiState.value)
      .filter((s) => s.status === 'running')
      .map((s) => s.id),
  )

  const hasStarting = computed(() =>
    Object.values(uiState.value).some((s) => s.status === 'starting'),
  )

  const hasStopping = computed(() =>
    Object.values(uiState.value).some((s) => s.status === 'stopping'),
  )

  const selectedCount = computed(() => selectedIds.value.length)
  const runningCount = computed(() => runningIds.value.length)

  const totalRamEstimateSelected = computed(() =>
    selectedIds.value.reduce((acc, id) => {
      const def = definitions.value.find((d) => d.id === id)
      return acc + (def?.ramEstimateMb ?? 0)
    }, 0),
  )

  /** Muat ulang definisi (setelah Change port atau custom service berubah). */
  async function reloadDefinitions(): Promise<void> {
    const defs = await invoke<ServiceDef[]>('load_services')
    definitions.value = defs
    initUiState(defs)
  }

  /** Stop lalu start satu service, mis. agar port baru dipakai. */
  async function restart(id: string): Promise<StartOutcome> {
    const current = uiState.value[id]
    if (!current) return { kind: 'failed', error: 'Service not found.' }
    if (current.status === 'running') {
      const error = await stop([id])
      if (error) return { kind: 'failed', error }
    }
    return start([id])
  }

  /** Semua pemanggil menunggu muatan yang sama; pemanggil kedua tidak boleh
   * lanjut dengan definisi yang masih kosong. */
  function load(): Promise<void> {
    loadPromise ??= doLoad()
    return loadPromise
  }

  async function doLoad(): Promise<void> {
    try {
      const [defs, stats] = await Promise.all([
        call<ServiceDef[]>('load_services'),
        call<ServiceStatus[]>('services_status').catch(() => null),
      ])

      if (defs) {
        definitions.value = defs
        if (stats) statuses.value = stats
        initUiState(defs)
      }

      await registerListener()
      await registerServicesActionListener()
      await registerStatsListener()
      registerPersistWatch()
    } catch (err) {
      loadPromise = null
      serviceError.value = typeof err === 'string' ? err : 'Failed to load services'
    }
  }

  function toggle(id: string): void {
    const entry = uiState.value[id]
    if (!entry) return
    const willSelect = !entry.selected
    uiState.value[id] = { ...entry, selected: willSelect }

    // Persist segera agar tray membaca Mutex Rust dengan selection terbaru,
    // tanpa menunggu debounce 500ms di registerPersistWatch.
    const newSelectedIds = Object.values(uiState.value)
      .filter((s) => s.selected)
      .map((s) => s.id)
    if (useConfig().loaded.value) {
      // Toggle = edit profil aktif: sinkronkan selection + serviceIds profil aktif.
      useConfig().applySelection(newSelectedIds)
      useConfig().saveImmediate().catch((err) => (serviceError.value = `Could not save the selection: ${String(err)}`))
    }

    if (willSelect) {
      if (entry.status !== 'running' && entry.status !== 'starting') {
        void start([id])
      }
    } else {
      if (entry.status === 'running' || entry.status === 'starting') {
        void stop([id])
      }
    }
  }

  async function start(ids?: string[], opts?: { force?: boolean }): Promise<StartOutcome> {
    const allSelected = selectedIds.value
    if ((ids ?? allSelected).length === 0) return { kind: 'nothing-selected' }

    const candidatePool = ids ?? allSelected
    const newOnes = candidatePool.filter((id) => {
      const current = uiState.value[id]
      return current && current.status !== 'running'
    })

    if (newOnes.length === 0) {
      useLogs('ENV').push({
        ts: new Date().toTimeString().slice(0, 8),
        src: 'ENV',
        text: 'nothing to start: all selected services are up',
      })
      return { kind: 'already-running' }
    }

    // Konflik = port dipakai proses lain (bukan container servel). "Start anyway" melewatinya.
    if (!opts?.force) {
      const conflicts = await call<PortConflict[]>('check_port_conflicts', { services: newOnes })
      if (conflicts && conflicts.length > 0) {
        portConflicts.value = conflicts
        for (const c of conflicts) {
          useLogs('ENV').push({
            ts: new Date().toTimeString().slice(0, 8),
            src: 'ENV',
            text: `port ${c.port} (${c.serviceName}) is used by another program`,
          })
        }
        return { kind: 'port-conflict', ids: conflicts.map((c) => c.serviceId) }
      }
    }
    portConflicts.value = []

    serviceError.value = null
    for (const id of newOnes) {
      if (uiState.value[id]) {
        uiState.value[id] = { ...uiState.value[id], status: 'starting', error: undefined }
        delete settledAt[id]
      }
    }

    try {
      // Yang dikirim: yang sedang berjalan + yang diminta. Compose memuat yang
      // berjalan supaya --remove-orphans tidak menghapusnya; service terpilih
      // yang sengaja dihentikan (Stop profil) tidak ikut menyala lagi.
      const payload = [...new Set([...runningIds.value, ...newOnes])]
      await invoke('services_start', { services: payload })
      for (const id of newOnes) settledAt[id] = Date.now()
      return { kind: 'started', ids: newOnes }
    } catch (err) {
      const msg = typeof err === 'string' ? err : 'services_start failed'
      serviceError.value = msg
      for (const id of newOnes) {
        const current = uiState.value[id]
        if (current?.status === 'starting') {
          uiState.value[id] = { ...current, status: 'error', error: msg }
        }
      }
      return { kind: 'failed', error: msg }
    }
  }

  async function stop(ids: string[]): Promise<string | undefined> {
    if (ids.length === 0) return

    const running = new Set(runningIds.value)
    serviceError.value = null
    for (const id of ids) {
      if (uiState.value[id]) {
        uiState.value[id] = { ...uiState.value[id], status: 'stopping', error: undefined }
        delete settledAt[id]
      }
    }

    try {
      await invoke('services_stop', { services: ids })
      for (const id of ids) settledAt[id] = Date.now()
    } catch (err) {
      const msg = typeof err === 'string' ? err : 'services_stop failed'
      serviceError.value = msg
      for (const id of ids) {
        const current = uiState.value[id]
        if (current?.status === 'stopping') {
          uiState.value[id] = { ...current, status: running.has(id) ? 'running' : 'error', error: msg }
        }
      }
      return msg
    }
  }

  // Hanya mengubah pilihan; container yang sedang jalan tetap jalan dan ikut
  // dikirim pada start berikutnya (lihat `start`), jadi tidak terhapus orphan.
  function applyProfile(id: string): void {
    const cfg = useConfig()
    const p = cfg.config.value.profiles.find((pr) => pr.id === id)
    if (!p) return
    setSelectedIds(p.serviceIds)
    cfg.setActiveProfile(id)
    cfg.saveImmediate().catch((err) => (serviceError.value = `Could not save the profile: ${String(err)}`))
  }

  function dismissPortConflicts(): void {
    portConflicts.value = []
  }

  // "Start anyway" dari banner konflik: start service yang tadi diblok, lewati probe.
  async function startIgnoringConflicts(): Promise<void> {
    const ids = portConflicts.value.map((c) => c.serviceId)
    portConflicts.value = []
    if (ids.length > 0) await start(ids, { force: true })
  }

  async function stopAll(): Promise<void> {
    serviceError.value = null
    const runningSnapshot = [...runningIds.value]
    for (const id of runningSnapshot) {
      if (uiState.value[id]) {
        uiState.value[id] = { ...uiState.value[id], status: 'stopping' }
        delete settledAt[id]
      }
    }

    try {
      await invoke('services_stop_all')
      for (const id of runningSnapshot) settledAt[id] = Date.now()
      if (runningSnapshot.length > 0) {
        useLogs('ENV').push({
          ts: new Date().toTimeString().slice(0, 8),
          src: 'ENV',
          text: `stopped ${runningSnapshot.length} service${runningSnapshot.length > 1 ? 's' : ''}, selection kept`,
        })
      }
    } catch (err) {
      const msg = typeof err === 'string' ? err : 'services_stop_all failed'
      serviceError.value = msg
      for (const id of Object.keys(uiState.value)) {
        const current = uiState.value[id]
        if (current?.status === 'stopping') {
          uiState.value[id] = { ...current, status: 'error', error: msg }
        }
      }
    }
  }

  return {
    definitions,
    statuses,
    uiState,
    serviceError,
    portConflicts,
    coreServices,
    additionalServices,
    customServices,
    selectedIds,
    runningIds,
    hasStarting,
    hasStopping,
    selectedCount,
    runningCount,
    totalRamEstimateSelected,
    load,
    toggle,
    syncStatuses,
    setSelectedIds,
    reconcileSelectedWithRunning,
    applyProfile,
    start,
    stop,
    stopAll,
    dismissPortConflicts,
    startIgnoringConflicts,
    reloadDefinitions,
    restart,
  }
}
