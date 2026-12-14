import type { ServiceDef } from '@/types/service'
import type { EnginePreference } from '@/types/prereq'
import type { Project, ProjectGroup } from '@/types/mise'

export interface Profile {
  id: string
  name: string
  serviceIds: string[]
}

export interface ConfigState {
  version: number
  selectedServiceIds: string[]
  profiles: Profile[]
  activeProfileId: string | null
  lastPhpVersion: string | null
  lastNodeVersion: string | null
  watchedPath: string | null
  autoStart: boolean
  /** Start projects marked "start on launch" when Kova opens. */
  autoStartProjects: boolean
  rememberSession: boolean
  minimizeToTray: boolean
  /** Notifikasi OS saat project, proses, atau service berhenti sendiri. */
  notifications?: boolean
  /** Zoom webview. */
  uiScale?: number
  /** Sejak config v5. */
  containerRuntime: EnginePreference
  /** Field config v6; tidak dibaca lagi (mise satu-satunya), disimpan agar config tetap utuh. */
  versionProvider: 'auto' | 'mise' | 'legacy'
  projects: Project[]
  /** Kelompok project dalam urutan tampil. Config lama tanpa field ini = tanpa kelompok. */
  groups?: ProjectGroup[]
  // Project aktif untuk konteks versi mise; null = Global.
  activeProjectId: string | null
  /** Quit Kova juga menghentikan service. */
  stopServicesOnQuit: boolean
  onboarded: boolean
  /** Services › Change port: port di PC per service id. */
  servicePorts?: Record<string, number>
  /** Services › Add service. */
  customServices?: ServiceDef[]
  /** Service yang tidak dinyalakan lagi otomatis saat berhenti sendiri. */
  serviceNoRestart?: string[]
  /** Runtimes › Add tool: tool mise tambahan (bun, rust, java…). */
  extraTools?: string[]
}

export const DEFAULT_CONFIG: ConfigState = {
  version: 7,
  selectedServiceIds: [],
  profiles: [{ id: 'default', name: 'Default', serviceIds: [] }],
  activeProfileId: 'default',
  lastPhpVersion: null,
  lastNodeVersion: null,
  watchedPath: null,
  autoStart: false,
  autoStartProjects: true,
  rememberSession: true,
  minimizeToTray: true,
  notifications: true,
  uiScale: 1,
  containerRuntime: 'auto',
  versionProvider: 'auto',
  projects: [],
  groups: [],
  activeProjectId: null,
  stopServicesOnQuit: true,
  onboarded: false,
}
