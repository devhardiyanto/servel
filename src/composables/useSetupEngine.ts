import { ref, computed, onMounted } from 'vue'
import { openExternal } from '@/utils/openExternal'
import { usePrereq } from '@/composables/usePrereq'
import { useTauri } from '@/composables/useTauri'
import { useConfig } from '@/composables/useConfig'
import { useToast } from '@/composables/useToast'
import type { EnginePreference } from '@/types/prereq'

export function useSetupEngine() {
  const toast = useToast()
  // Platform dipakai untuk menampilkan instruksi prasyarat yang sesuai OS.
  // Default "windows" (target utama) sampai command resolve.
  const { call } = useTauri()
  const platform = ref<string>('windows')
  onMounted(async () => {
    const p = await call<string>('get_platform')
    if (p) platform.value = p
  })
  const isLinux = computed<boolean>(() => platform.value === 'linux')
  const isWindows = computed<boolean>(() => platform.value === 'windows')

  const {
    status,
    checking,
    startingEngine,
    startEngineError,
    canContinue,
    engineInstalledButNotRunning,
    check,
    startEngine,
  } = usePrereq()

  const isWslc = computed<boolean>(() => status.value?.engine === 'wslc')

  const { config: cfg, setContainerRuntime } = useConfig()
  const switching = ref(false)
  async function useEngine(kind: EnginePreference): Promise<void> {
    switching.value = true
    try {
      await setContainerRuntime(kind)
      await check()
    } finally {
      switching.value = false
    }
  }

  function openUrl(url: string): void {
    void openExternal(url)
  }

  async function copy(text: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(text)
      toast.show(`Copied ${text}`)
    } catch {
      toast.error('Could not copy the command. Select the text and copy it manually.', { copy: false })
    }
  }

  const DOCKER_DESKTOP_URL = 'https://www.docker.com/products/docker-desktop/'
  const WSL_RELEASES_URL = 'https://github.com/microsoft/WSL/releases'

  // Langkah 1: engine
  const ENGINE_OPTIONS = [
    { value: 'wslc', label: 'WSL containers' },
    { value: 'docker', label: 'Docker' },
    { value: 'auto', label: 'Auto' },
  ]
  const enginePref = computed<EnginePreference>(() => cfg.value.containerRuntime)
  function onEnginePref(v: string): void {
    if (v !== enginePref.value) void useEngine(v as EnginePreference)
  }

  type RowState = 'checking' | 'ok' | 'warn' | 'off'
  interface EngineRow {
    id: 'wslc' | 'docker'
    name: string
    state: RowState
    text: string
    recommended: boolean
    inUse: boolean
  }

  /** Satu baris per engine, dengan hasil pemeriksaannya. */
  const engineRows = computed<EngineRow[]>(() => {
    const s = status.value
    const rows: EngineRow[] = []
    if (isWindows.value) {
      let state: RowState = 'checking'
      let text = 'Checking wsl --version…'
      if (s) {
        if (s.wslc_available) {
          const quiet = s.engine === 'wslc' && !s.engine_running
          state = quiet ? 'warn' : 'ok'
          text = quiet ? 'Installed, but not responding' : `Ready${s.wsl_version ? ` · WSL ${s.wsl_version}` : ''}`
        } else if (s.wsl_version) {
          state = 'warn'
          text = `WSL ${s.wsl_version} is too old · needs 3.0.1 or newer`
        } else {
          state = 'off'
          text = 'Not found'
        }
      }
      rows.push({ id: 'wslc', name: 'WSL containers', state, text, recommended: true, inUse: !!s && s.engine === 'wslc' })
    }
    let state: RowState = 'checking'
    let text = 'Checking…'
    if (s) {
      const active = s.engine === 'docker'
      if (active && s.engine_problem === 'permission') {
        state = 'warn'
        text = 'Installed · permission denied on the Docker socket'
      } else if (active && s.engine_running && s.engine_problem === 'compose') {
        state = 'warn'
        text = `Running${s.engine_version ? ` · v${s.engine_version}` : ''} · Compose v2 missing`
      } else if (active && s.engine_running) {
        state = 'ok'
        text = `Running${s.engine_version ? ` · v${s.engine_version}` : ''}`
      } else if (s.docker_available || (active && s.engine_installed)) {
        state = active ? 'warn' : 'ok'
        text = active ? 'Installed, but not running' : 'Installed'
      } else {
        state = 'off'
        text = isWindows.value && s.wslc_available ? 'Not found · not needed on Windows' : 'Not found'
      }
    }
    rows.push({ id: 'docker', name: 'Docker', state, text, recommended: false, inUse: !!s && s.engine === 'docker' })
    return rows
  })

  /** WSL terlalu lama / belum ada, sementara engine yang dipakai WSL containers. */
  const wslTooOld = computed<boolean>(
    () => isWindows.value && !!status.value && isWslc.value && !status.value.engine_installed,
  )
  const wslTooOldTitle = computed<string>(() => {
    const v = status.value?.wsl_version
    return v ? `WSL ${v} is too old for WSL containers` : 'WSL containers need WSL 3.0.1 or newer'
  })

  /** Docker terpasang tetapi user belum di grup `docker` / Compose v2 tidak ada. */
  const dockerProblem = computed(() => (status.value?.engine === 'docker' ? status.value.engine_problem ?? null : null))
  const DOCKER_GROUP_CMD = 'sudo usermod -aG docker $USER'
  const COMPOSE_CMD = 'sudo apt install docker-compose-plugin'
  const COMPOSE_DOCS_URL = 'https://docs.docker.com/compose/install/linux/'

  /** Docker dipakai tapi belum terpasang. */
  const dockerMissing = computed<boolean>(
    () => !!status.value && status.value.engine === 'docker' && !status.value.engine_installed,
  )
  const dockerInstallUrl = computed<string>(() =>
    isLinux.value ? 'https://docs.docker.com/engine/install/' : DOCKER_DESKTOP_URL,
  )

  const showElevatedWarning = computed<boolean>(
    () => isWindows.value && isWslc.value && !!status.value?.elevated,
  )

  return {
    status, checking, startingEngine, startEngineError, canContinue, engineInstalledButNotRunning,
    check, startEngine, isWslc, isWindows, isLinux, platform, switching, useEngine, openUrl, copy,
    WSL_RELEASES_URL, ENGINE_OPTIONS, enginePref, onEnginePref, engineRows, wslTooOld, wslTooOldTitle,
    dockerProblem, DOCKER_GROUP_CMD, COMPOSE_CMD, COMPOSE_DOCS_URL, dockerMissing, dockerInstallUrl,
    showElevatedWarning,
  }
}
