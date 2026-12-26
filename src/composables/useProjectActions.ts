// Aksi project yang dipakai daftar, panel detail, palet, dan dialog.
// State dibagi (singleton) supaya error dan status sibuk satu project terlihat
// sama di daftar dan di panel detail.
import { claimOpen, claimedIds, releaseOpen, type ClaimResult } from './openClaim'
import { inject, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { openLocalhost, unavailable } from './openLocalhost'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { useConfig } from '@/composables/useConfig'
import { isActive, useProjectRuntime, type SiteState } from '@/composables/useProjectRuntime'
import { useLogs } from '@/composables/useLogs'
import { inBuildPhase } from '@/utils/buildPhase'
import { useLogFocus } from '@/composables/useLogFocus'
import { useOpenOutcome } from '@/composables/useOpenOutcome'
import { useToast } from '@/composables/useToast'
import { announce } from '@/composables/useStatusAnnouncer'
import { SetViewKey } from '@/types/navigation'
import type { Project, ProjectGroup } from '@/types/mise'
import type { MenuItem } from '@/components/ui/UiMenu.vue'
import { projectMenu } from '@/utils/projectMenu'
import { groupIdOf, moveProject, shiftProject } from '@/utils/projectGroups'

const errors = ref<Record<string, string>>({})
const busy = ref<Record<string, boolean>>({})
/** Start yang ditolak sebelum prosesnya ada (port dipakai, command tidak ditemukan). */
const startFailed = ref<Record<string, boolean>>({})
/** Port yang baru diganti dari kartu di Overview, supaya pengguna tahu apa yang berubah. */
export interface PortNote { kind: 'moved' | 'printed'; from: number; to: number }
const portNotes = ref<Record<string, PortNote>>({})
/** Project yang drawer "Project settings"-nya terbuka. */
const editingId = ref<string | null>(null)
/** Project yang sedang dikonfirmasi untuk dihapus. */
const removingId = ref<string | null>(null)
/** Modal Add project. */
const adding = ref(false)
/** Project yang sedang dipilih di layar Projects (palet Artisan memakainya). */
const selectedProjectId = ref<string | null>(null)
/** Folder yang sudah dipilih untuk Add project (mis. "Add to Kova" dari editor); null = dialog folder. */
const addingPath = ref<string | null>(null)
/** Modal New project (dari template). */
const creating = ref(false)
/**
 * Start on open: project yang sedang dinyalakan karena Open (atau Copy URL)
 * diklik saat berhenti. Browser baru dibuka setelah port menjawab.
 */
export interface OpeningState {
  /** Waktu mulai (ms), untuk "Waiting · 4 s". */
  since: number
  /** `true` = buka browser setelah siap; `false` = hanya Copy URL. */
  browse: boolean
}
const opening = ref<Record<string, OpeningState>>({})
/** Batas tunggu port menjawab sebelum Open dibatalkan. */
const OPEN_TIMEOUT_MS = 180_000
/** Project yang harus dipilih saat layar Projects dibuka (dari Logs). */
const selectRequest = ref<string | null>(null)
/** Tab panel detail; diubah dari luar ("Environment" di banner). */
const detailTab = ref<'overview' | 'env' | 'logs' | 'dumps' | 'mail' | 'profile' | 'routes' | 'queue' | 'database'>('overview')
/**
 * Kelompok baru yang namanya sedang diketik (belum tersimpan). `projectId`
 * = project yang ikut dipindah setelah nama disimpan ("Move to group › New group…").
 */
const draftGroup = ref<{ projectId: string | null } | null>(null)
/** Kelompok yang namanya sedang diubah di tempat. */
const renamingGroupId = ref<string | null>(null)

const STATE_LABEL: Record<SiteState, string> = {
  stopped: 'stopped',
  starting: 'starting',
  running: 'running',
  unresponsive: 'not answering',
  exited: 'stopped',
}

export function projectUrl(p: Project): string {
  return `http://localhost:${p.port}`
}

/** Project dijalankan sebagai container (Dockerfile / compose), bukan command. */
export function isContainerMode(p: Project): boolean {
  return p.runMode === 'dockerfile' || p.runMode === 'compose'
}

export function canRun(p: Project): boolean {
  return !!p.path && (isContainerMode(p) || !!p.command?.trim()) && (p.port ?? 0) >= 1024
}

export function missingReason(p: Project): string {
  if (!p.path) return 'Choose the project folder first.'
  if (!isContainerMode(p) && !p.command?.trim()) return 'No command yet. Open Project settings and fill it in.'
  if ((p.port ?? 0) < 1024) return 'Set a port (1024–65535) in Project settings.'
  return ''
}

export function useProjectActions() {
  const setView = inject(SetViewKey, () => {})
  const { config } = useConfig()
  const runtime = useProjectRuntime()
  const logFocus = useLogFocus()
  const toast = useToast()
  const outcome = useOpenOutcome()
  const { lines: logs } = useLogs()

  function setError(id: string, msg: string): void {
    errors.value = { ...errors.value, [id]: msg }
  }

  async function run(p: Project, fn: () => Promise<void>): Promise<boolean> {
    setError(p.id, '')
    startFailed.value = { ...startFailed.value, [p.id]: false }
    busy.value = { ...busy.value, [p.id]: true }
    try {
      await fn()
      return true
    } catch (err) {
      setError(p.id, String(err))
      startFailed.value = { ...startFailed.value, [p.id]: !isActive(runtime.stateOf(p.id)) }
      return false
    } finally {
      busy.value = { ...busy.value, [p.id]: false }
    }
  }

  /** Titik status: gagal start terlihat berbeda dari berhenti biasa. */
  function dotOf(p: Project): SiteState {
    const s = runtime.stateOf(p.id)
    return s === 'stopped' && startFailed.value[p.id] ? 'exited' : s
  }

  function stateLabel(p: Project): string {
    const info = runtime.infoOf(p.id)
    const building = p.runMode === 'dockerfile' && inBuildPhase(p.name, logs.value)
    if (dotOf(p) === 'exited' && info?.state !== 'exited') return /\bport \d+ is used by another program/.test(errors.value[p.id] ?? '') ? 'port in use' : 'could not start'
    if (building && info?.state === 'exited') return 'build failed'
    if (building && info?.state === 'starting') return 'building'
    if (info?.state === 'exited') return info.exitCode !== null ? `exited (${info.exitCode})` : 'exited'
    return STATE_LABEL[runtime.stateOf(p.id)]
  }

  function takenPorts(exceptId?: string): number[] {
    return config.value.projects.filter((p) => p.id !== exceptId && (p.port ?? 0) > 0).map((p) => p.port as number)
  }

  async function browse(p: Project, waiting = false): Promise<void> {
    const cancelled = () => waiting && !opening.value[p.id]
    const running = () => runtime.stateOf(p.id) === 'running'
    const error = await openLocalhost(p.port, () => !cancelled() && running())
    if (!cancelled() && (error || !running())) {
      const cause = error || unavailable(p.port)
      toast.error(cause)
      outcome.set({ projectId: p.id, stage: running() ? 'browser' : 'server', cause, service: null })
    }
  }

  function clearOpening(id: string): void {
    const next = { ...opening.value }
    delete next[id]
    opening.value = next
  }

  /**
   * Tunggu sampai project `running` (port menjawab). `false` bila berhenti,
   * gagal, dibatalkan (Cancel menghapus `opening`), atau melewati batas waktu.
   */
  function waitUntilRunning(p: Project): Promise<boolean> {
    return new Promise((resolve) => {
      const started = Date.now()
      const timer = window.setInterval(() => {
        const state = runtime.stateOf(p.id)
        const cancelled = !opening.value[p.id]
        const failed = state === 'unresponsive' || state === 'exited' || (state === 'stopped' && Date.now() - started > 3000) || !!errors.value[p.id]
        if (state === 'running' || cancelled || failed || Date.now() - started > OPEN_TIMEOUT_MS) {
          window.clearInterval(timer)
          resolve(state === 'running' && !cancelled)
        }
      }, 250)
    })
  }

  /**
   * Open localhost. Project yang berhenti dinyalakan dulu (service profilnya
   * ikut, seperti Start), lalu browser dibuka setelah port menjawab, supaya
   * tidak membuka halaman error.
   */
  async function open(p: Project, opts: { browse?: boolean } = {}): Promise<void> {
    const wantBrowse = opts.browse ?? true
    const state = runtime.stateOf(p.id)
    if (opening.value[p.id]) return
    setError(p.id, '')
    outcome.clear(p.id)
    if (state === 'running') {
      if (!wantBrowse) return
      // CR-03: Open ganda pada project yang sudah berjalan tetap satu browser.
      const claim = await claimOpen(p.id)
      if (!claim.ok) return claimFailed(p, claim)
      try {
        await browse(p)
      } finally {
        releaseOpen(p.id)
      }
      return
    }
    if (state === 'unresponsive') {
      toast.error(unavailable(p.port))
      outcome.set({ projectId: p.id, stage: 'server', cause: unavailable(p.port), service: null })
      return
    }
    if (!canRun(p)) {
      setError(p.id, missingReason(p))
      return
    }
    opening.value = { ...opening.value, [p.id]: { since: Date.now(), browse: wantBrowse } }
    // UX-11: satu Open per project untuk jendela utama dan tray.
    const claim = await claimOpen(p.id)
    if (!claim.ok) {
      clearOpening(p.id)
      return claimFailed(p, claim)
    }
    announce(`Starting ${p.name} before opening localhost:${p.port}`)
    try {
      if (state !== 'starting') {
        // UX-08: service profil dulu. Gagal = dev server dilewati, browser tidak dibuka.
        const failed = await outcome.prepareServices(p)
        if (!opening.value[p.id]) return
        if (failed) {
          outcome.set({ projectId: p.id, stage: 'services', cause: failed.cause, service: failed })
          announce(`${p.name} wasn't opened. ${failed.cause}`)
          return
        }
        await run(p, () => runtime.start(p))
      }
      const ready = !errors.value[p.id] && (await waitUntilRunning(p))
      const cancelled = !opening.value[p.id]
      if (ready && !cancelled) {
        if (wantBrowse) await browse(p, true)
        else toast.show(`${p.name} is running at ${projectUrl(p)}`)
      } else if (!cancelled) {
        if (!errors.value[p.id] && runtime.stateOf(p.id) === 'starting') {
          setError(
            p.id,
            `localhost:${p.port} did not answer within ${OPEN_TIMEOUT_MS / 1000} seconds, so the browser was not opened. Check the log for what the server printed.`,
          )
        }
        const cause = errors.value[p.id] || `${p.name} stopped before localhost:${p.port} answered, so the browser was not opened.`
        outcome.set({ projectId: p.id, stage: 'server', cause, service: null })
        toast.show(`${p.name} wasn't opened`, { tone: 'error', action: { label: 'View log', run: () => viewLog(p) } })
      }
    } finally {
      clearOpening(p.id)
      releaseOpen(p.id)
    }
  }

  /** CR-06: klaim gagal tidak menyalakan apa pun; penyebabnya tampil. */
  function claimFailed(p: Project, claim: Exclude<ClaimResult, { ok: true }>): void {
    if (claim.reason === 'elsewhere') toast.show(`${p.name} is already opening from the tray`)
    if (claim.reason !== 'error') return
    const cause = `Kova could not reserve Open for ${p.name}, so nothing was started. Try again. ${claim.error}`
    setError(p.id, cause)
    toast.error(cause)
  }

  /** `site-opening-changed`: Cancel dari tray juga membatalkan penantian di sini. */
  function syncOpening(ids: string[]): void {
    for (const id of claimedIds()) if (!ids.includes(id)) clearOpening(id)
    for (const id of ids) outcome.clear(id)
  }

  /** Cancel pada Start on open: hentikan dev server yang baru dinyalakan untuk Open ini. */
  async function cancelOpen(p: Project): Promise<void> {
    if (!opening.value[p.id]) return
    clearOpening(p.id)
    outcome.clear(p.id)
    await run(p, () => runtime.stop(p.id))
    announce(`Cancelled opening ${p.name}`)
  }

  function viewLog(p: Project): void {
    logFocus.focusProject(p.name)
    setView('logs')
  }

  const groups = (): ProjectGroup[] => config.value.groups ?? []

  /** Kalimat pengumuman posisi project di kelompoknya. */
  function positionText(id: string): string {
    const p = config.value.projects.find((x) => x.id === id)
    if (!p) return ''
    const gid = groupIdOf(p, groups())
    const same = config.value.projects.filter((x) => groupIdOf(x, groups()) === gid)
    const where = gid ? (groups().find((g) => g.id === gid)?.name ?? '') : 'Ungrouped'
    return `${p.name} moved to position ${same.findIndex((x) => x.id === id) + 1} of ${same.length} in ${where}`
  }

  /** Geser satu langkah di kelompoknya (Alt+↑/↓, Move up/down). */
  async function shift(p: Project, delta: -1 | 1): Promise<boolean> {
    const next = shiftProject(config.value.projects, groups(), p.id, delta)
    if (!next) return false
    await useConfig().setProjects(next)
    announce(positionText(p.id))
    return true
  }

  /** Pindah ke kelompok lain (null = Ungrouped), sebelum `beforeId` atau di akhir. */
  async function moveTo(p: Project, groupId: string | null, beforeId: string | null = null): Promise<void> {
    await useConfig().setProjects(moveProject(config.value.projects, groups(), p.id, groupId, beforeId))
    announce(positionText(p.id))
  }

  function canShift(p: Project, delta: -1 | 1): boolean {
    return shiftProject(config.value.projects, groups(), p.id, delta) !== null
  }

  /** Start semua project di kelompok yang bisa dijalankan dan belum aktif. */
  function startGroup(gid: string | null): void {
    for (const p of config.value.projects) {
      if (groupIdOf(p, groups()) === gid && canRun(p) && !isActive(runtime.stateOf(p.id))) void run(p, () => runtime.start(p))
    }
  }

  function stopGroup(gid: string | null): void {
    for (const p of config.value.projects) {
      if (groupIdOf(p, groups()) === gid && isActive(runtime.stateOf(p.id))) void run(p, () => runtime.stop(p.id))
    }
  }

  function menuItems(p: Project): MenuItem[] {
    return projectMenu(p, groups(), (delta) => canShift(p, delta))
  }

  async function onMenu(p: Project, id: string): Promise<void> {
    setError(p.id, '')
    try {
      if (id === 'folder' || id === 'terminal' || id === 'vscode') {
        await invoke('project_open_in', { target: id, path: p.path, projectId: p.id })
      } else if (id === 'copy-url') {
        await navigator.clipboard.writeText(projectUrl(p))
        toast.show(`Copied ${projectUrl(p)}`)
        // Start on open: alamat yang disalin langsung bisa dipakai.
        if (!isActive(runtime.stateOf(p.id)) && canRun(p)) void open(p, { browse: false })
      } else if (id === 'settings') {
        editingId.value = p.id
      } else if (id === 'remove') {
        if (p.id === selectedProjectId.value && !(await useUnsavedGuard().confirmDatabaseLeave())) return
        removingId.value = p.id
      } else if (id === 'up' || id === 'down') {
        await shift(p, id === 'up' ? -1 : 1)
      } else if (id === 'move-new') {
        renamingGroupId.value = null
        draftGroup.value = { projectId: p.id }
      } else if (id.startsWith('move:')) {
        await moveTo(p, id.slice(5) || null)
      }
    } catch (err) {
      setError(p.id, String(err))
    }
  }

  return {
    errors,
    busy,
    editingId,
    removingId,
    adding,
    addingPath,
    selectedProjectId,
    creating,
    detailTab,
    selectRequest,
    draftGroup,
    renamingGroupId,
    shift,
    moveTo,
    startGroup,
    stopGroup,
    /** Buka layar Projects dengan project ini terpilih. */
    openProject(p: Project): void {
      selectRequest.value = p.id
      setView('projects')
    },
    stateLabel, dotOf, startFailed, portNotes,
    takenPorts,
    setError,
    start: (p: Project) => run(p, () => runtime.start(p)),
    stop: (p: Project) => run(p, () => runtime.stop(p.id)),
    restart: (p: Project) => run(p, () => runtime.restart(p)),
    open,
    cancelOpen,
    syncOpening,
    opening,
    viewLog,
    menuItems,
    onMenu,
  }
}
