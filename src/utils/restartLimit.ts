// UX-09: kartu "Automatic restart stopped" per project atau service.
import type { AutoRestartEvent } from '@/composables/useAutoRestart'

export interface RestartLimit {
  kind: 'project' | 'service'
  id: string
  name: string
  attempts: number
  /** Penyebab terakhir yang aman; null = tidak tersedia. */
  cause: string | null
  /** Start again sedang berjalan. */
  busy: boolean
}

export const keyOf = (kind: 'project' | 'service', id: string) => `${kind}:${id}`

/** Event `auto-restart` → kartu baru, atau null bila restart masih berjalan. */
export function limitFrom(e: AutoRestartEvent): RestartLimit | null {
  if (!e.gaveUp) return null
  return { kind: e.kind, id: e.id, name: e.name, attempts: e.attempts ?? e.max, cause: e.lastError ?? null, busy: false }
}

export function limitText(l: RestartLimit): string {
  const tries = `${l.attempts} ${l.attempts === 1 ? 'attempt' : 'attempts'} failed.`
  return l.cause ? `${tries} Last error: ${l.cause}.` : `${tries} Kova did not receive a reason. View log shows the last output.`
}
