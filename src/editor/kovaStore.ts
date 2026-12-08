// Keadaan Kova untuk jendela editor (KE1 K2 prefix k, K5 view Kova): project
// yang foldernya ada di jendela ini, status dev server, service profilnya, dan
// baris Logs terakhir. Dibaca dari command dan event yang sama dengan jendela
// utama (`sites_runtime`, `site-status-changed`, `services_status`, `cmd-output`).
import { computed, reactive, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { emit, listen } from '@tauri-apps/api/event'
import { openUrl } from '@tauri-apps/plugin-opener'
import { useConfig } from '@/composables/useConfig'
import { useProjectRuntime, type SiteState } from '@/composables/useProjectRuntime'
import { samePath } from '@/utils/paths'
import type { Project } from '@/types/mise'
import type { ServiceDef, ServiceStatus } from '@/types/service'
import { showMain } from './api'

export interface LogLine { line: string; level: 'error' | 'warn' | null; at: number }
/** Layar di jendela utama yang dibuka "Show in Kova" (lihat listener `kova-editor-show` di App.vue). */
export type KovaScreen = 'projects' | 'logs' | 'services'

/** Baris Logs yang disimpan per project selama jendela ini terbuka. */
const LOG_KEEP = 50

const { config, load } = useConfig()
const rt = useProjectRuntime()
const folders = ref<string[]>([])
const defs = ref<ServiceDef[]>([])
const svcRunning = ref<Record<string, boolean>>({})
const svcKnown = ref(false)
const logs = reactive<Record<string, LogLine[]>>({})
const busy = reactive<Record<string, 'start' | 'stop' | 'restart' | 'services'>>({})
const error = ref('')
const loaded = ref(false)
let listening = false

/** Project Kova yang foldernya sama dengan salah satu folder jendela ini. */
const projects = computed<Project[]>(() =>
  config.value.projects.filter((p) => p.path && folders.value.some((f) => samePath(f, p.path))),
)

function runnable(p: Project): boolean {
  return !!p.path && !!p.command?.trim() && (p.port ?? 0) >= 1024
}

function stateOf(p: Project): SiteState {
  return rt.stateOf(p.id)
}

/** Service profil project: id dari profilnya, nama dan port dari definisi service. */
function servicesOf(p: Project): { id: string; name: string; port: string; running: boolean }[] {
  const prof = config.value.profiles.find((x) => x.id === p.profileId)
  if (!prof) return []
  return prof.serviceIds.map((id) => {
    const d = defs.value.find((x) => x.id === id)
    const port = config.value.servicePorts?.[id] ?? d?.ports[0]?.host ?? ''
    return { id, name: d?.name ?? id, port: port ? String(port) : '', running: !!svcRunning.value[id] }
  })
}

function profileName(p: Project): string | null {
  return config.value.profiles.find((x) => x.id === p.profileId)?.name ?? null
}

function logsOf(p: Project): LogLine[] {
  return logs[p.name] ?? []
}

async function refresh(): Promise<void> {
  try { await load() } catch { /* config tidak terbaca: daftar project kosong */ }
  try {
    defs.value = await invoke<ServiceDef[]>('load_services')
  } catch { defs.value = [] }
  try {
    const list = await invoke<ServiceStatus[]>('services_status')
    svcRunning.value = Object.fromEntries(list.map((s) => [s.id, s.running]))
    svcKnown.value = true
  } catch {
    // Engine tidak menjawab: status service tidak diketahui (bukan "stopped").
    svcKnown.value = false
  }
  loaded.value = true
}

async function ensure(roots: string[]): Promise<void> {
  folders.value = roots
  if (listening) return
  listening = true
  await Promise.all([
    listen<{ line: string; source?: string; level?: string }>('cmd-output', (e) => {
      const src = e.payload.source
      if (!src || !config.value.projects.some((p) => p.name === src)) return
      const list = logs[src] ?? (logs[src] = [])
      const level = e.payload.level === 'error' || e.payload.level === 'warn' ? e.payload.level : null
      list.push({ line: e.payload.line, level, at: Date.now() })
      if (list.length > LOG_KEEP) list.splice(0, list.length - LOG_KEEP)
    }),
    listen<Record<string, boolean>>('container-status-snapshot', (e) => { svcRunning.value = { ...e.payload }; svcKnown.value = true }),
    listen<{ service: string; running: boolean }>('container-status-changed', (e) => {
      svcRunning.value = { ...svcRunning.value, [e.payload.service]: e.payload.running }
    }),
  ])
  await refresh()
}

async function act(p: Project, kind: 'start' | 'stop' | 'restart'): Promise<void> {
  if (busy[p.id]) return
  error.value = ''
  busy[p.id] = kind
  try {
    // Config terbaru dari disk: perubahan di jendela utama ikut terpakai.
    await load().catch(() => undefined)
    const fresh = config.value.projects.find((x) => x.id === p.id) ?? p
    if (kind === 'start') await rt.start(fresh)
    else if (kind === 'restart') await rt.restart(fresh)
    else await rt.stop(fresh.id)
  } catch (e) {
    error.value = `${p.name}: ${String(e)}`
  } finally {
    delete busy[p.id]
  }
}

async function startServices(p: Project): Promise<void> {
  const ids = servicesOf(p).map((s) => s.id)
  if (!ids.length || busy[p.id]) return
  error.value = ''
  busy[p.id] = 'services'
  try {
    // Sama dengan popup tray: yang sedang berjalan disertakan supaya tidak ikut berhenti.
    const keep = Object.keys(svcRunning.value).filter((k) => svcRunning.value[k])
    await emit('services-action', { action: 'start', services: ids })
    await invoke('services_start', { services: [...new Set([...keep, ...ids])] })
  } catch (e) {
    error.value = `Services: ${String(e)}`
  } finally {
    delete busy[p.id]
  }
}

async function openLocalhost(p: Project): Promise<void> {
  try { await openUrl(`http://localhost:${p.port}`) } catch (e) { error.value = String(e) }
}

/** Bawa jendela utama ke depan di layar itu, dengan project ini terpilih. */
async function showInKova(screen: KovaScreen, p: Project | null): Promise<void> {
  await emit('kova-editor-show', { screen, projectId: p?.id ?? null })
  await showMain()
}

export function useKova() {
  return {
    config, projects, defs, svcKnown, error, loaded, busy,
    ensure, refresh, runnable, stateOf, servicesOf, profileName, logsOf,
    start: (p: Project) => act(p, 'start'),
    stop: (p: Project) => act(p, 'stop'),
    restart: (p: Project) => act(p, 'restart'),
    startServices, openLocalhost, showInKova,
    info: (p: Project) => rt.infoOf(p.id),
  }
}

/** Teks status dev server untuk tampilan dan pembaca layar. */
export function stateText(state: SiteState, runnable: boolean, exitCode: number | null | undefined): string {
  if (state === 'running') return 'running'
  if (state === 'starting') return 'starting'
  if (state === 'unresponsive') return 'not answering'
  if (state === 'exited') return exitCode !== null && exitCode !== undefined ? `exited (${exitCode})` : 'exited'
  return runnable ? 'stopped' : 'not set up'
}
