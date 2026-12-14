import { ref, computed } from 'vue'
import { useConfig } from './useConfig'
import { useEngineStatus } from './useEngineStatus'

export function useEngineRecovery() {
  const {
    engineStatus,
    engine,
    engineLabel,
    wslcAvailable,
    lastError: engineLastError,
    refresh: refreshEngine,
  } = useEngineStatus()

  const refreshingEngine = ref(false)
  async function handleEngineRefresh(): Promise<void> {
    if (refreshingEngine.value) return
    refreshingEngine.value = true
    try {
      await refreshEngine()
    } finally {
      refreshingEngine.value = false
    }
  }

  // Docker mati tapi WSLC tersedia → tawarkan pindah engine satu klik.
  const canSwitchToWslc = computed(() => engine.value === 'docker' && wslcAvailable.value)
  async function switchToWslc(): Promise<void> {
    if (refreshingEngine.value) return
    refreshingEngine.value = true
    try {
      await useConfig().setContainerRuntime('wslc')
      await refreshEngine()
    } finally {
      refreshingEngine.value = false
    }
  }

  return {
    engineStatus, engine, engineLabel, engineLastError, refreshingEngine,
    handleEngineRefresh, canSwitchToWslc, switchToWslc,
  }
}
