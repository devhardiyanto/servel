// Permintaan "buka Logs untuk project ini" dari layar lain. Layar Logs
// membacanya saat dibuka, atau langsung bila sedang terbuka (watch).
import { ref } from 'vue'

export interface LogFocus {
  /** Nama project atau id service. */
  name: string
  /** `laravel` = sumber Laravel log project itu, bukan output dev server. */
  source: 'output' | 'laravel' | 'service'
}

const pending = ref<LogFocus | null>(null)

export function useLogFocus() {
  function focusProject(name: string): void {
    pending.value = { name, source: 'output' }
  }
  /** Logs › Laravel log project itu (dari "Show in Laravel log" di Kova Editor). */
  function focusLaravel(name: string): void {
    pending.value = { name, source: 'laravel' }
  }
  function focusService(id: string): void {
    pending.value = { name: id, source: 'service' }
  }
  function take(): LogFocus | null {
    const f = pending.value
    pending.value = null
    return f
  }
  return { focusProject, focusLaravel, focusService, take, pending }
}
