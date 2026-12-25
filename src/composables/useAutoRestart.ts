// Toast saat Kova menyalakan lagi project atau service yang mati sendiri
// (self-healing, `heal.rs`). Didaftarkan sekali dari App.vue.
import { listen } from '@tauri-apps/api/event'
import { useToast } from '@/composables/useToast'
import { useRestartLimits } from '@/composables/useRestartLimits'

export interface AutoRestartEvent {
  kind: 'project' | 'service'
  id: string
  name: string
  attempt: number
  max: number
  gaveUp: boolean
  /** UX-09: restart yang sudah dicoba (opsional untuk event lama). */
  attempts?: number
  lastError?: string | null
  /** Container dihapus dari luar Kova, bukan mati sendiri. */
  removed?: boolean
}

export function autoRestartText(e: AutoRestartEvent): string {
  if (e.gaveUp) return `${e.name} keeps crashing. Kova restarted it ${e.attempts ?? e.max} times in 5 minutes and stopped trying.`
  return e.removed
    ? `${e.name} was removed outside Kova. Creating it again.`
    : `${e.name} crashed and was restarted (${e.attempt} of ${e.max})`
}

let registered = false

export function registerAutoRestartToasts(viewLog: (e: AutoRestartEvent) => void): void {
  if (registered) return
  registered = true
  const toast = useToast()
  void listen<AutoRestartEvent>('auto-restart', (ev) => {
    const e = ev.payload
    useRestartLimits().receive(e)
    toast.show(autoRestartText(e), {
      tone: e.gaveUp ? 'error' : 'info',
      action: { label: 'View log', run: () => viewLog(e) },
      timed: !e.gaveUp,
    })
  })
}
