import { computed, ref, watch, type Ref } from 'vue'
import type { Project } from '@/types/mise'
import { useProjectActions } from '@/composables/useProjectActions'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { invoke } from '@tauri-apps/api/core'
import { dumpsEnabled, loadDumpsEnabled, type DumpsStatus } from '@/composables/useDumps'
import { useServices } from '@/composables/useServices'

export function useProjectTabs(p: Ref<Project>) {
  const tab = useProjectActions().detailTab
  const services = useServices()
  const guard = useUnsavedGuard()
  async function selectTab(next: string): Promise<void> {
    if (next === tab.value) return
    if (tab.value === 'database' && !(await guard.confirmDatabaseLeave())) {
      document.getElementById('pd-tab-database')?.focus()
      return
    }
    tab.value = next as typeof tab.value
  }

  // Dumps: tab tampil bila saklarnya menyala dan project punya
  // symfony/var-dumper (backend yang memeriksa vendor/).
  /** NC1: tab Logs project Laravel bisa menampilkan storage/logs/laravel.log. */
  const laravelProject = computed(() => /laravel/i.test(p.value.kind ?? '') && !!p.value.path)
  const logSource = ref<'kova' | 'laravel'>('kova')
  const logSources = [
    { value: 'kova', label: 'Kova output' },
    { value: 'laravel', label: 'Laravel log' },
  ]
  const dumpsSupported = ref(false)
  const dumpsCount = ref(0)
  async function checkDumps(): Promise<void> {
    await loadDumpsEnabled()
    if (!dumpsEnabled.value || !p.value.path || p.value.wsl) {
      dumpsSupported.value = false
      return
    }
    try {
      const s = await invoke<DumpsStatus>('dumps_status', { projectId: p.value.id, projectPath: p.value.path })
      dumpsSupported.value = s.supported
      dumpsCount.value = s.count
    } catch {
      dumpsSupported.value = false
    }
  }
  watch([() => p.value.id, () => p.value.path, dumpsEnabled], () => void checkDumps(), { immediate: true })
  watch(dumpsSupported, (ok) => { if (!ok && tab.value === 'dumps') tab.value = 'overview' })
  function onDumpsStatus(s: DumpsStatus): void {
    dumpsCount.value = s.count
  }

  // Mail per project: dev server yang dijalankan Kova di PC ini (bukan WSL atau container).
  const mailTab = computed(
    () => !!p.value.path && !p.value.wsl && (p.value.runMode ?? 'command') === 'command' && services.definitions.value.some((d) => d.id === 'mailpit'),
  )
  watch(mailTab, (ok) => { if (!ok && tab.value === 'mail') tab.value = 'overview' })

  // Profile request (N-E): tab untuk project PHP. Tombol Profile next request di
  // Inspector pindah ke tab ini dan langsung merekam bila siap.
  const profileTab = ref(false)
  const profileArm = ref(false)
  async function checkProfile(): Promise<void> {
    if (!p.value.path) {
      profileTab.value = false
      return
    }
    profileTab.value = await invoke<boolean>('profile_supported', { projectId: p.value.id }).catch(() => false)
  }
  watch([() => p.value.id, () => p.value.path], () => void checkProfile(), { immediate: true })
  watch(profileTab, (ok) => { if (!ok && tab.value === 'profile') tab.value = 'overview' })
  function profileNext(): void {
    tab.value = 'profile'
    profileArm.value = true
  }

  // BA N-D3/N-D4: Routes dan Queue untuk project Laravel di PC ini.
  const laravelTools = computed(() => laravelProject.value && !p.value.wsl)
  watch(laravelTools, (ok) => { if (!ok && (tab.value === 'routes' || tab.value === 'queue')) tab.value = 'overview' })
  /** Diketahui setelah tab Queue dibuka; artisan tidak dijalankan hanya untuk angka ini. */
  const queueFailed = ref(0)
  watch(() => p.value.id, () => (queueFailed.value = 0))
  function showLaravelLog(): void {
    logSource.value = 'laravel'
    tab.value = 'logs'
  }

  const tabs = computed(() => [
    { value: 'overview', label: 'Overview' },
    { value: 'env', label: 'Environment', badge: Object.keys(p.value.env ?? {}).length || undefined },
    { value: 'logs', label: 'Logs' },
    ...(p.value.path ? [{ value: 'database', label: 'Database' }] : []),
    ...(dumpsSupported.value ? [{ value: 'dumps', label: 'Dumps', badge: dumpsCount.value || undefined }] : []),
    ...(mailTab.value ? [{ value: 'mail', label: 'Mail' }] : []),
    ...(profileTab.value ? [{ value: 'profile', label: 'Profile' }] : []),
    ...(laravelTools.value ? [{ value: 'routes', label: 'Routes' }, { value: 'queue', label: 'Queue', badge: queueFailed.value || undefined, alert: true }] : []),
  ])

  return {
    tabs, laravelProject, logSource, logSources, dumpsSupported, onDumpsStatus, mailTab, profileTab, profileArm,
    profileNext, laravelTools, queueFailed, showLaravelLog, selectTab,
  }
}
