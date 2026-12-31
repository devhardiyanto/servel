import type { ServiceDef } from '@/types/service'
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { samePath } from '@/utils/paths'
import type { EnginePreference } from '@/types/prereq'
import type { Project, ProjectGroup } from '@/types/mise'

import { DEFAULT_CONFIG, type ConfigState } from '@/types/config'
import { CANCEL, createConfigWriter } from './configWriter'
export type { ConfigState, Profile } from '@/types/config'

const config = ref<ConfigState>(structuredClone(DEFAULT_CONFIG))
const loaded = ref(false)
/** Pesan bila config.json tidak terbaca; kosong bila baik. */
const loadError = ref('')

let saveTimer: ReturnType<typeof setTimeout> | null = null

// Isi config tidak dicetak ke console: memuat nilai Environment (password, kunci API).
const saveFailed = ref('')
/** Nilai yang gagal disimpan (sudah dikembalikan), untuk Try again di Settings. */
const saveFailedPatch = ref<Partial<ConfigState>>({})

const writer = createConfigWriter<ConfigState>({
  get: () => config.value,
  set: (value) => (config.value = value),
  write: (value) => invoke<void>('config_write', { config: value }),
})

function cancelScheduled(): void {
  if (saveTimer !== null) clearTimeout(saveTimer)
  saveTimer = null
}

async function writeConfig(): Promise<void> {
  cancelScheduled()
  await writer.flush()
}

function scheduleSave(): void {
  cancelScheduled()
  saveTimer = setTimeout(() => {
    saveTimer = null
    // Canvas S-Settings › Error: toggle kembali ke nilai tersimpan dan pesan tampil.
    const wanted = JSON.parse(JSON.stringify(config.value)) as ConfigState
    void writer.saveDeferred((err) => {
      const keys = (Object.keys(wanted) as (keyof ConfigState)[]).filter((k) => JSON.stringify(wanted[k]) !== JSON.stringify(config.value[k]))
      saveFailedPatch.value = Object.fromEntries(keys.map((k) => [k, wanted[k]]))
      saveFailed.value = String(err)
    })
  }, 500)
}

/**
 * Ubah config lalu tulis segera, berurutan dengan penulisan lain. Bila gagal,
 * hanya perubahan ini yang dibatalkan dan error diteruskan.
 */
async function commit(mutate: () => void): Promise<void> {
  cancelScheduled()
  await writer.commit(mutate)
}

export function useConfig() {
  async function load(): Promise<void> {
    let result: ConfigState
    try {
      result = await invoke<ConfigState>('config_read')
    } catch (err) {
      loadError.value = String(err)
      throw err
    }
    loadError.value = ''
    config.value = result
    writer.markSaved(result)
    loaded.value = true
  }

  async function save(): Promise<void> {
    await writeConfig()
  }

  // Tray membaca config dari backend: toggle tidak boleh menunggu debounce 500 ms.
  async function saveImmediate(): Promise<void> {
    await writeConfig()
  }

  function setAutoStart(value: boolean): void {
    config.value.autoStart = value
    scheduleSave()
  }

  function setAutoStartProjects(value: boolean): void {
    config.value.autoStartProjects = value
    scheduleSave()
  }

  /** Port di PC untuk satu service; `null` = kembali ke port bawaan. Disimpan langsung. */
  async function setServicePort(id: string, port: number | null): Promise<void> {
    const next = { ...(config.value.servicePorts ?? {}) }
    if (port === null) delete next[id]
    else next[id] = port
    await commit(() => (config.value.servicePorts = next))
  }

  /** Restart after a crash per service; bawaan menyala. Disimpan langsung. */
  async function setServiceRestart(id: string, on: boolean): Promise<void> {
    const rest = (config.value.serviceNoRestart ?? []).filter((x) => x !== id)
    await commit(() => (config.value.serviceNoRestart = on ? rest : [...rest, id]))
  }

  /** Tambah atau ganti custom service (id sama = ganti). Disimpan langsung. */
  async function saveCustomService(def: ServiceDef): Promise<void> {
    const list = (config.value.customServices ?? []).filter((d) => d.id !== def.id)
    await commit(() => (config.value.customServices = [...list, def]))
  }

  async function addExtraTool(tool: string): Promise<void> {
    await commit(() => {
      const list = config.value.extraTools ?? []
      if (!list.includes(tool)) config.value.extraTools = [...list, tool]
    })
  }

  async function removeExtraTool(tool: string): Promise<void> {
    await commit(() => (config.value.extraTools = (config.value.extraTools ?? []).filter((t) => t !== tool)))
  }

  async function removeCustomService(id: string): Promise<void> {
    await commit(() => {
      config.value.customServices = (config.value.customServices ?? []).filter((d) => d.id !== id)
      for (const p of config.value.profiles) p.serviceIds = p.serviceIds.filter((x) => x !== id)
      if (config.value.servicePorts?.[id] != null) {
        const next = { ...config.value.servicePorts }
        delete next[id]
        config.value.servicePorts = next
      }
    })
  }

  function setRememberSession(value: boolean): void {
    config.value.rememberSession = value
    scheduleSave()
  }

  function setStopServicesOnQuit(value: boolean): void {
    config.value.stopServicesOnQuit = value
    scheduleSave()
  }

  /** Tandai onboarding selesai; disimpan langsung supaya tidak hilang bila Kova segera ditutup. */
  async function markOnboarded(): Promise<void> {
    if (config.value.onboarded) return
    await commit(() => (config.value.onboarded = true))
  }

  function setUiScale(value: number): void {
    config.value.uiScale = value
    scheduleSave()
  }

  function setMinimizeToTray(value: boolean): void {
    config.value.minimizeToTray = value
    scheduleSave()
  }

  function setNotifications(value: boolean): void {
    config.value.notifications = value
    scheduleSave()
  }

  // Project & konteks versi ditulis segera: backend mise membaca config dari
  // disk untuk menentukan cwd, jadi debounce akan membuat konteks tertinggal.
  async function addProject(path: string, extra: Partial<Project> = {}): Promise<Project | null> {
    const clean = path.replace(/[\\/]+$/, '')
    if (!clean) return null
    const exists = config.value.projects.find((p) => samePath(p.path, clean))
    if (exists) return exists
    const name = clean.split(/[\\/]/).pop() || clean
    const project: Project = { id: crypto.randomUUID(), name, ...extra, path: clean }
    await commit(() => (config.value.projects = [...config.value.projects, project]))
    return project
  }

  async function removeProject(id: string): Promise<void> {
    await commit(() => {
      config.value.projects = config.value.projects.filter((p) => p.id !== id)
      if (config.value.activeProjectId === id) config.value.activeProjectId = null
    })
  }

  async function setActiveProject(id: string | null): Promise<void> {
    await commit(() => (config.value.activeProjectId = id))
  }

  async function updateProject(id: string, patch: Partial<Project>): Promise<void> {
    await commit(() => (config.value.projects = config.value.projects.map((p) => (p.id === id ? { ...p, ...patch, id } : p))))
  }

  // Kelompok dan urutan ditulis segera: popup tray dan menu Linux membaca
  // config dari disk.
  async function createGroup(name: string, projectId?: string): Promise<ProjectGroup> {
    const group: ProjectGroup = { id: crypto.randomUUID(), name: name.trim(), collapsed: false }
    await commit(() => {
      config.value.groups = [...(config.value.groups ?? []), group]
      const moving = projectId ? config.value.projects.find((p) => p.id === projectId) : undefined
      if (moving) config.value.projects = [...config.value.projects.filter((p) => p.id !== projectId), { ...moving, groupId: group.id }]
    })
    return group
  }

  async function renameGroup(id: string, name: string): Promise<void> {
    await commit(() => (config.value.groups = (config.value.groups ?? []).map((g) => (g.id === id ? { ...g, name: name.trim() } : g))))
  }

  /** Hapus kelompok; project di dalamnya pindah ke Ungrouped. */
  async function deleteGroup(id: string): Promise<void> {
    await commit(() => {
      config.value.groups = (config.value.groups ?? []).filter((g) => g.id !== id)
      config.value.projects = config.value.projects.map((p) => (p.groupId === id ? { ...p, groupId: null } : p))
    })
  }

  function setGroupCollapsed(id: string, collapsed: boolean): void {
    config.value.groups = (config.value.groups ?? []).map((g) => (g.id === id ? { ...g, collapsed } : g))
    scheduleSave()
  }

  async function setProjects(projects: Project[]): Promise<void> {
    await commit(() => (config.value.projects = projects))
  }

  /** Ubah project dan grup dari isi terbaru. `null` dari `change` = tidak ada yang ditulis. */
  async function changeProjects(change: (projects: Project[], groups: ProjectGroup[]) => { projects: Project[]; groups: ProjectGroup[] } | null): Promise<void> {
    await writer.commit(() => {
      const next = change(config.value.projects, config.value.groups ?? [])
      if (!next) return CANCEL
      // Baru di sini: bila dibatalkan, simpan tertunda milik setting lain tetap jalan.
      cancelScheduled()
      config.value.projects = next.projects
      config.value.groups = next.groups
    })
  }

  async function setProjectProfile(projectId: string, profileId: string | null): Promise<void> {
    await commit(() => (config.value.projects = config.value.projects.map((p) => (p.id === projectId ? { ...p, profileId } : p))))
  }

  // Tulis segera (bukan debounce): backend me-resolve ulang engine saat
  // config_write, dan caller langsung re-probe status sesudahnya.
  async function setContainerRuntime(value: EnginePreference): Promise<void> {
    await commit(() => (config.value.containerRuntime = value))
  }

  // Selection = proyeksi profil aktif. Set selectedServiceIds DAN serviceIds
  // profil aktif dalam satu langkah, agar konsisten dgn re-proyeksi backend
  // (yang menurunkan selectedServiceIds dari profil aktif saat write).
  function syncSelection(ids: string[]): void {
    config.value.selectedServiceIds = [...ids]
    const activeId = config.value.activeProfileId
    if (activeId) {
      const p = config.value.profiles.find((pr) => pr.id === activeId)
      if (p) p.serviceIds = [...ids]
    }
  }

  function updateSelectedServices(ids: string[]): void {
    if (!config.value.rememberSession) return
    syncSelection(ids)
    scheduleSave()
  }

  // Switch di Services: simpan langsung ke profil aktif, tanpa melihat rememberSession.
  function applySelection(ids: string[]): void {
    syncSelection(ids)
  }

  function createProfile(name: string, serviceIds: string[] = []): string {
    const id = crypto.randomUUID()
    config.value.profiles.push({ id, name, serviceIds: [...serviceIds] })
    scheduleSave()
    return id
  }

  function renameProfile(id: string, name: string): void {
    const p = config.value.profiles.find((pr) => pr.id === id)
    if (!p) return
    p.name = name
    scheduleSave()
  }

  // Profil terakhir tidak bisa dihapus. Menghapus profil aktif memindahkan pilihan ke
  // profil pertama yang tersisa; hasilnya id profil aktif yang baru.
  function deleteProfile(id: string): string | null {
    if (config.value.profiles.length <= 1) return config.value.activeProfileId
    const idx = config.value.profiles.findIndex((pr) => pr.id === id)
    if (idx < 0) return config.value.activeProfileId
    config.value.profiles.splice(idx, 1)
    if (config.value.activeProfileId === id) {
      const fallback = config.value.profiles[0]
      config.value.activeProfileId = fallback.id
      config.value.selectedServiceIds = [...fallback.serviceIds]
    }
    scheduleSave()
    return config.value.activeProfileId
  }

  // Set profil aktif + turunkan selectedServiceIds dari serviceIds-nya. Sinkron
  // ke uiState (switch) ditangani useServices.applyProfile.
  function setActiveProfile(id: string): void {
    const p = config.value.profiles.find((pr) => pr.id === id)
    if (!p) return
    config.value.activeProfileId = id
    config.value.selectedServiceIds = [...p.serviceIds]
    scheduleSave()
  }

  function setLastPhpVersion(version: string | null): void {
    config.value.lastPhpVersion = version
    scheduleSave()
  }

  function setLastNodeVersion(version: string | null): void {
    config.value.lastNodeVersion = version
    scheduleSave()
  }

  async function reset(): Promise<void> {
    await commit(() => (config.value = structuredClone(DEFAULT_CONFIG)))
  }

  return {
    saveFailed,
    saveFailedPatch,
    retryFailedSave(): void {
      saveFailed.value = ''
      Object.assign(config.value, saveFailedPatch.value)
      scheduleSave()
    },
    config,
    loaded,
    loadError,
    load,
    save,
    saveImmediate,
    scheduleSave,
    setAutoStart,
    setAutoStartProjects,
    setServicePort,
    setServiceRestart,
    saveCustomService,
    addExtraTool,
    removeExtraTool,
    removeCustomService,
    setRememberSession,
    setMinimizeToTray,
    setNotifications,
    setStopServicesOnQuit,
    markOnboarded,
    setContainerRuntime,
    setUiScale,
    addProject,
    removeProject,
    updateProject,
    setActiveProject,
    setProjectProfile,
    createGroup,
    renameGroup,
    deleteGroup,
    setGroupCollapsed,
    setProjects,
    changeProjects,
    updateSelectedServices,
    applySelection,
    createProfile,
    renameProfile,
    deleteProfile,
    setActiveProfile,
    setLastPhpVersion,
    setLastNodeVersion,
    reset,
  }
}
