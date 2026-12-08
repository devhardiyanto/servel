// Dev server project untuk chip di title bar Kova Editor (KE1 K1). Memakai
// command Kova yang sudah ada (`site_start`, `site_restart`, `site_stop`,
// `site_open`) dan status dari `sites_runtime` / event `site-status-changed`.
// Satu jendela editor = satu folder utama = paling banyak satu project.
import { reactive } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type { SiteRuntime, SiteState } from '@/composables/useProjectRuntime'
import { samePath } from './paths'

/** Project dari config Kova. Dikirim utuh ke `site_start` seperti di jendela utama. */
interface Project { id: string; name: string; path: string; port: number; [k: string]: unknown }

export const dev = reactive({
  /** Project Kova untuk folder utama jendela ini, atau null. */
  project: null as Project | null,
  state: 'stopped' as SiteState,
  /** Port yang dicetak app, selain itu port project. */
  port: null as number | null,
  /** Tombol sedang menunggu perintah (Start, Restart, Stop). */
  busy: false,
})

let folder = ''
let un: UnlistenFn[] = []

function apply(list: SiteRuntime[]): void {
  const p = dev.project
  const r = p ? list.find((x) => x.id === p.id) : undefined
  dev.state = r?.state ?? 'stopped'
  dev.port = r?.printedPort ?? p?.port ?? null
}

/** Baca ulang project dari config Kova (project bisa ditambah setelah jendela dibuka). */
export async function refreshProject(): Promise<void> {
  if (!folder) return
  try {
    const cfg = await invoke<{ projects?: Project[] }>('config_read')
    dev.project = (cfg.projects ?? []).find((p) => p.path && samePath(p.path, folder)) ?? null
    apply(await invoke<SiteRuntime[]>('sites_runtime'))
  } catch {
    dev.project = null
  }
}

export async function initDevServer(primary: string): Promise<void> {
  folder = primary
  if (!un.length) {
    un.push(await listen<SiteRuntime[]>('site-status-changed', (e) => apply(e.payload)))
    const onFocus = () => void refreshProject()
    window.addEventListener('focus', onFocus)
    un.push(() => window.removeEventListener('focus', onFocus))
  }
  await refreshProject()
}

export function disposeDevServer(): void {
  for (const f of un) f()
  un = []
}

export const isRunning = (s: SiteState) => s === 'running' || s === 'unresponsive'

const NOT_PROJECT = 'This folder is not a Kova project. Add it to Kova to run its dev server from here.'

async function act(fn: (p: Project) => Promise<unknown>): Promise<void> {
  const p = dev.project
  if (!p) throw new Error(NOT_PROJECT)
  dev.busy = true
  try {
    await fn(p)
  } finally {
    dev.busy = false
  }
}

export const startDev = () => act((project) => invoke('site_start', { project }))
export const restartDev = () => act((project) => invoke('site_restart', { project }))
export const stopDev = () => act((p) => invoke('site_stop', { id: p.id }))
/** Buka localhost di browser (Kova menunggu port menjawab dulu). */
export async function openDev(): Promise<void> {
  const p = dev.project
  if (!p) throw new Error(NOT_PROJECT)
  await invoke('site_open', { project: p })
}
