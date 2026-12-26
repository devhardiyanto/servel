<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { ref, computed, provide, onMounted, onUnmounted, h, watch } from 'vue'
import { useStatusAnnouncer } from '@/composables/useStatusAnnouncer'
import { listen } from '@tauri-apps/api/event'
import type { Component } from 'vue'
import { SetViewKey } from './types/navigation'
import type { ViewName } from './types/navigation'
import Onboarding from './views/Onboarding.vue'
import Dashboard from './views/Dashboard.vue'
import Settings from './views/Settings.vue'
import LogsViewer from './views/LogsViewer.vue'
import ProjectsView from './views/ProjectsView.vue'
import NavRail from './components/shell/NavRail.vue'
import StatusBar from './components/shell/StatusBar.vue'
import CommandPalette from './components/CommandPalette.vue'
import ArtisanModal from './components/ArtisanModal.vue'
import ToastHost from './components/ui/ToastHost.vue'
import UpdatePopover from './components/shell/UpdatePopover.vue'
import AutoStartNotice from './components/shell/AutoStartNotice.vue'
import { useAutoStart } from './composables/useAutoStart'
import { useEngineStatus } from './composables/useEngineStatus'
import { useUpdateCheck } from './composables/useUpdateCheck'
import { useToast } from './composables/useToast'
import { openExternal } from './utils/openExternal'
import { useServices } from './composables/useServices'
import { useConfig } from './composables/useConfig'
import { useVersionContext } from './composables/useVersionContext'
import UnsavedChangesModal from './components/UnsavedChangesModal.vue'
import { registerAutoRestartToasts } from './composables/useAutoRestart'
import { useScaffoldJob } from './composables/useScaffoldJob'
import { useOpenOutcome } from './composables/useOpenOutcome'
import { useLogFocus } from './composables/useLogFocus'
import { useEditorEntry } from './composables/useEditorEntry'
import { useProjectActions } from './composables/useProjectActions'
import { editorSpike } from './editor/api'
import { useUnsavedGuard } from './composables/useUnsavedGuard'

// Onboarding hanya sampai pernah diselesaikan sekali. Sampai config
// terbaca, tidak ada layar yang dirender, supaya onboarding tidak berkedip.
const currentView = ref<ViewName | null>(null)
const quitting = ref<{ stopServices: boolean } | null>(null)
const palette = ref<InstanceType<typeof CommandPalette> | null>(null)

// Settings dipakai dua kali: halaman Settings dan halaman Runtimes.
const RuntimesView: Component = { render: () => h(Settings, { mode: 'runtimes' }) }
const SettingsView: Component = { render: () => h(Settings, { mode: 'settings' }) }

const viewMap: Record<Exclude<ViewName, 'onboarding'>, Component> = {
  projects: ProjectsView,
  services: Dashboard,
  runtimes: RuntimesView,
  logs: LogsViewer,
  settings: SettingsView,
}

const viewComponent = computed(() =>
  currentView.value === null || currentView.value === 'onboarding' ? null : viewMap[currentView.value],
)

async function setView(view: ViewName | 'dashboard'): Promise<void> {
  const next = view === 'dashboard' ? 'services' : view
  if (next === currentView.value) return
  // Isian Environment yang belum disimpan hilang saat layar diganti.
  if (!(await unsavedGuard.confirmLeave())) return
  currentView.value = next
}

const unsavedGuard = useUnsavedGuard()
provide(SetViewKey, setView)

const { runAutoStartOnce } = useAutoStart()
const { refresh: refreshEngineStatus } = useEngineStatus()
const { check: checkUpdate, startAutoCheck, consumeJustUpdated } = useUpdateCheck()
const updatedToast = useToast()
async function announceUpdated(): Promise<void> {
  const u = await consumeJustUpdated()
  if (!u) return
  updatedToast.show(`Updated to Kova ${u.to}`, { action: { label: "What's new", run: () => void openExternal(u.url) } })
}

// Polling RAM dijeda saat jendela tersembunyi.
const docHidden = ref(document.hidden)
document.addEventListener('visibilitychange', () => (docHidden.value = document.hidden))
watch(
  () => (docHidden.value ? 'paused' : currentView.value === 'services' ? 'fast' : 'normal'),
  (mode) => {
    void invoke('stats_set_mode', { mode }).catch(() => {})
  },
  { immediate: true },
)

// Settings → General → Interface size (zoom webview).
const uiCfg = useConfig()
// Setting yang gagal disimpan sudah dikembalikan oleh useConfig; beri tahu sekali.
watch(uiCfg.saveFailed, (msg) => {
  // Settings menampilkannya sebagai kartu dengan Try again.
  if (!msg || currentView.value === 'settings') return
  updatedToast.error(`Could not save the setting, so it was changed back: ${msg}`)
  uiCfg.saveFailed.value = ''
})
watch(
  () => uiCfg.config.value.uiScale ?? 1,
  (scale) => {
    void getCurrentWebview().setZoom(scale).catch(() => {})
  },
  { immediate: true },
)
const { load: loadServices, setSelectedIds, reconcileSelectedWithRunning } = useServices()

// Pilihan service dipulihkan di sini juga, bukan hanya saat layar Services
// dibuka: palet perintah bisa menyalakan service dari layar mana pun.
async function restoreServiceSelection(): Promise<void> {
  await loadServices()
  const cfg = useConfig()
  if (!cfg.loaded.value) await cfg.load()
  const ids = cfg.config.value.selectedServiceIds
  if (ids.length > 0) setSelectedIds(ids)
  reconcileSelectedWithRunning()
}

async function chooseFirstView(): Promise<void> {
  const cfg = useConfig()
  try {
    if (!cfg.loaded.value) await cfg.load()
  } catch {
    // Config tidak terbaca: Projects menampilkan errornya dengan Try again.
    currentView.value = 'projects'
    return
  }
  currentView.value = cfg.config.value.onboarded ? 'projects' : 'onboarding'
}

const announcer = useStatusAnnouncer()
const versionCtx = useVersionContext()

// Kembali ke Kova (mis. setelah memasang WSL, Docker, atau mise di
// terminal) memeriksa ulang engine dan mise, jadi hasil deteksi lama tidak
// bertahan sampai Kova ditutup. Paling sering sekali per 10 detik.
let lastFocusCheck = 0
const editorEntry = useEditorEntry()
function onWindowFocus(): void {
  // Status jendela editor (Open / Show window) selalu diperbarui saat kembali.
  void editorEntry.refresh()
  const now = Date.now()
  if (now - lastFocusCheck < 10_000) return
  lastFocusCheck = now
  void refreshEngineStatus()
  void versionCtx.refresh()
}

onMounted(() => {
  void chooseFirstView()
  void listen<{ stopServices: boolean }>('app-quitting', (e) => (quitting.value = e.payload))
  // NC4: link kova:// ke luar folder project tidak dibuka diam-diam.
  void listen<{ path: string; reason: string }>('kova-link-refused', (e) => {
    useToast().show(`Kova didn't open ${e.payload.path}. ${e.payload.reason}`, {
      tone: 'error',
      action: { label: 'Copy path', run: () => void navigator.clipboard?.writeText(e.payload.path).catch(() => undefined) },
    })
  })
  // S3: "Add to Kova" di editor untuk folder yang bukan project membuka Add
  // project dengan folder itu; Kova tidak menambahkannya diam-diam.
  void listen<{ path: string }>('kova-add-project', (e) => {
    const actions = useProjectActions()
    void setView('projects')
    actions.addingPath.value = e.payload.path
    actions.adding.value = true
  })
  void listen<{ name: string; folders: string[] }>('kova-make-workspace', (e) => {
    void editorEntry.makeWorkspace(e.payload.name, e.payload.folders)
  })
  // NC3: "Show in Laravel log" di Kova Editor → Logs › Laravel log project itu.
  void listen<{ projectId: string }>('kova-show-laravel-log', (e) => {
    const p = useConfig().config.value.projects.find((x) => x.id === e.payload.projectId)
    if (!p) return
    useLogFocus().focusLaravel(p.name)
    void setView('logs')
  })
  // KE1 K5/K2: "Show in Kova", "Open Logs", "Open Services" dari Kova Editor.
  void listen<{ screen: 'projects' | 'logs' | 'services'; projectId: string | null }>('kova-editor-show', (e) => {
    const p = useConfig().config.value.projects.find((x) => x.id === e.payload.projectId)
    if (e.payload.screen === 'logs') {
      if (p) useLogFocus().focusProject(p.name)
      void setView('logs')
    } else if (e.payload.screen === 'projects') {
      if (p) useProjectActions().selectRequest.value = p.id
      void setView('projects')
    } else void setView('services')
  })
  // UX-11: hasil Open dari tray dan Cancel dari tray tampil sama di sini.
  void useOpenOutcome().listenTray()
  void listen<string[]>('site-opening-changed', (e) => useProjectActions().syncOpening(e.payload))
  // UX-10: New project yang disembunyikan selesai di layar mana pun.
  useScaffoldJob().onNotify((text, failed) => {
    const run = () => {
      useScaffoldJob().hidden.value = false
      useProjectActions().creating.value = true
      void setView('projects')
    }
    useToast().show(text, { tone: failed ? 'error' : 'ok', action: { label: 'View details', run } })
  })
  registerAutoRestartToasts((e) => {
    if (e.kind === 'project') useLogFocus().focusProject(e.name)
    else useLogFocus().focusService(e.id)
    void setView('logs')
  })
  void runAutoStartOnce()
  void refreshEngineStatus()
  void checkUpdate()
  startAutoCheck()
  void announceUpdated()
  void restoreServiceSelection()
  lastFocusCheck = Date.now()
  window.addEventListener('focus', onWindowFocus)
  window.addEventListener('keydown', onOpenFolderKey)
})
onUnmounted(() => {
  window.removeEventListener('focus', onWindowFocus)
  window.removeEventListener('keydown', onOpenFolderKey)
})

/** Ctrl O (Cmd O): Open folder… di Kova Editor dari mana pun di Kova (S0, S1). */
function onOpenFolderKey(e: KeyboardEvent): void {
  if (!editorSpike.value || e.altKey || e.shiftKey || e.key.toLowerCase() !== 'o' || !(e.ctrlKey || e.metaKey)) return
  e.preventDefault()
  void editorEntry.openFolder()
}
</script>

<template>
  <div class="sr-only" role="status" aria-live="polite">{{ announcer.polite.value }}</div>
  <div class="sr-only" role="alert">{{ announcer.assertive.value }}</div>
  <div v-if="quitting" class="quitting" role="alert" aria-busy="true">
    <span class="quitting__spinner" aria-hidden="true"></span>
    <span class="quitting__title">{{ quitting.stopServices ? 'Stopping services…' : 'Quitting…' }}</span>
    <span class="quitting__hint">Kova closes when everything has stopped.</span>
  </div>
  <div v-else-if="currentView === null" class="shell" aria-busy="true">
    <NavRail current="projects" />
    <main class="shell-main"><ProjectsView loading /></main>
  </div>
  <Onboarding v-else-if="currentView === 'onboarding'" />
  <div v-else class="shell">
    <NavRail :current="currentView" @go="setView" @palette="palette?.show()" />
    <main class="shell-main">
      <AutoStartNotice />
      <component :is="viewComponent" />
    </main>
    <StatusBar class="shell-status" />
    <UpdatePopover />
    <CommandPalette ref="palette" :view="currentView" @go="setView" />
    <ArtisanModal />
    <UnsavedChangesModal />
  </div>
  <ToastHost />
</template>

<style scoped>
.quitting {
  height: 100vh;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--space-2);
  background: var(--bg);
  color: var(--text);
}
.quitting__title { font-size: var(--text-md); font-weight: 600; }
.quitting__hint { font-size: var(--text-sm); color: var(--muted); }
.quitting__spinner {
  width: 20px;
  height: 20px;
  margin-bottom: var(--space-2);
  border: 2px solid var(--border-strong);
  border-top-color: var(--accent);
  border-radius: 50%;
  animation: quit-spin 0.8s linear infinite;
}
@keyframes quit-spin { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .quitting__spinner { animation: none; } }
.shell {
  display: grid;
  grid-template-columns: 200px 1fr;
  grid-template-rows: 1fr auto;
  height: 100vh;
  overflow: hidden;
}
.shell-main {
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}
/* Logs memakai latar gelap sampai ke tepi: banner update di atasnya ikut latar
   header Logs, supaya tidak tampak sebagai pita terpisah. */
.shell-main:has(.view-logs-viewer) { background: var(--surface); }
.shell-main > :deep(*:not(.ub)) {
  flex: 1;
  min-height: 0;
}
.shell-status { grid-column: 1 / -1; }
</style>
