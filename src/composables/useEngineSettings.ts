import { invoke } from '@tauri-apps/api/core'
import { useConfig } from '@/composables/useConfig'
import { useServices } from '@/composables/useServices'
import { ENGINE_LABEL, type EnginePreference, type PrereqStatus } from '@/types/prereq'
import { useEngineStatus } from '@/composables/useEngineStatus'
import { computed, ref, onMounted, onUnmounted } from 'vue'

export function useEngineSettings() {
  const { config, setContainerRuntime } = useConfig()
  const composePath = ref<string>('')
  const engineInfo = ref<PrereqStatus | null>(null)
  const checkingEngine = ref(false)
  const switchingEngine = ref(false)
  const platform = ref<string>('windows')
  const engineRunning = computed<boolean | null>(() => engineInfo.value?.engine_running ?? null)
  const activeEngineLabel = computed<string>(() =>
    engineInfo.value ? ENGINE_LABEL[engineInfo.value.engine] : 'Checking…',
  )

  const ENGINE_OPTIONS: { value: EnginePreference; label: string }[] = [
    { value: 'auto', label: 'Auto' },
    { value: 'wslc', label: 'WSL containers' },
    { value: 'docker', label: 'Docker' },
  ]

  const { refresh: refreshEngineBanner } = useEngineStatus()

  async function fetchComposePath(): Promise<void> {
    try {
      composePath.value = await invoke<string>('get_compose_path')
    } catch {
      composePath.value = ''
    }
  }

  // Waktu pemeriksaan terakhir, ditampilkan di samping Check again.
  const engineCheckedAt = ref<number | null>(null)
  const engineCheckedText = computed(() => {
    if (engineCheckedAt.value === null) return ''
    const t = new Date(engineCheckedAt.value)
    return `Checked at ${t.toTimeString().slice(0, 5)}`
  })

  async function checkEngine(): Promise<void> {
    checkingEngine.value = true
    try {
      engineInfo.value = await invoke<PrereqStatus>('check_prerequisites')
    } catch {
      engineInfo.value = null
    } finally {
      checkingEngine.value = false
      engineCheckedAt.value = Date.now()
    }
  }

  // Docker dipakai, tetapi WSL containers sudah ada di PC ini.
  const suggestWslc = computed(
    () =>
      platform.value === 'windows' &&
      engineInfo.value?.engine === 'docker' &&
      !!engineInfo.value?.wslc_available,
  )

  // Kembali ke Kova setelah memasang WSL/Docker di luar Kova memeriksa
  // ulang engine, supaya "not installed" tidak tertahan sampai Kova ditutup.
  let lastEngineCheck = 0
  function onWindowFocus(): void {
    if (checkingEngine.value || Date.now() - lastEngineCheck < 10_000) return
    lastEngineCheck = Date.now()
    void checkEngine()
  }
  onMounted(() => {
    lastEngineCheck = Date.now()
    window.addEventListener('focus', onWindowFocus)
  })
  onUnmounted(() => window.removeEventListener('focus', onWindowFocus))

  /** Engine waiting for confirmation in the Switch engine dialog. */
  const pendingEngine = ref<EnginePreference | null>(null)
  const { runningCount: servicesRunning } = useServices()
  function requestEngine(value: EnginePreference): void {
    if (switchingEngine.value || config.value.containerRuntime === value) return
    pendingEngine.value = value
  }
  async function confirmEngine(): Promise<void> {
    const v = pendingEngine.value
    pendingEngine.value = null
    if (v) await chooseEngine(v)
  }

  async function chooseEngine(value: EnginePreference): Promise<void> {
    if (switchingEngine.value || config.value.containerRuntime === value) return
    switchingEngine.value = true
    try {
      await setContainerRuntime(value)
      await checkEngine()
      await refreshEngineBanner()
    } finally {
      switchingEngine.value = false
    }
  }

  return {
    composePath, engineInfo, checkingEngine, switchingEngine, platform, engineRunning,
    activeEngineLabel, ENGINE_OPTIONS, fetchComposePath, checkEngine, engineCheckedText,
    suggestWslc, pendingEngine, servicesRunning, requestEngine, confirmEngine,
  }
}
