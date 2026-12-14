import { ref, watch } from 'vue'
import { SLOW_DEFAULT_MS } from '@/utils/inspector'

export function useInspectorPreferences(projectId: () => string) {
  // Ambang lambat dan Only slow per project: kenyamanan di browser storage.
  const KEY = () => `kova.inspector.${projectId()}`
  function readPrefs(): { slowMs: number; onlySlow: boolean } {
    try {
      const v = JSON.parse(localStorage.getItem(KEY()) ?? '{}') as { slowMs?: number; onlySlow?: boolean }
      return { slowMs: typeof v.slowMs === 'number' && v.slowMs > 0 ? v.slowMs : SLOW_DEFAULT_MS, onlySlow: !!v.onlySlow }
    } catch {
      return { slowMs: SLOW_DEFAULT_MS, onlySlow: false }
    }
  }
  const prefs = ref(readPrefs())
  watch(prefs, (p) => {
    try { localStorage.setItem(KEY(), JSON.stringify(p)) } catch { /* tanpa storage: hanya sesi ini */ }
  }, { deep: true })

  return {
    prefs, readPrefs,
  }
}
