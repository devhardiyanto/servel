// UX-09: batas restart otomatis tercapai. Kartu tetap ada sampai target pulih
// atau dinyalakan lagi lewat Start again (jalur manual yang sama dengan Start,
// yang juga mengosongkan hitungan restart di Rust).
import { ref } from 'vue'
import { keyOf, limitFrom, type RestartLimit } from '@/utils/restartLimit'
import type { AutoRestartEvent } from '@/composables/useAutoRestart'

/** Restart otomatis yang berhasil selama Kova berjalan, untuk panel dan daftar service. */
export interface RecentRestart { at: number; count: number; removed: boolean }
const recent = ref<Record<string, RecentRestart>>({})
const limits = ref<Record<string, RestartLimit>>({})

function receive(e: AutoRestartEvent): void {
  const l = limitFrom(e)
  const key = keyOf(e.kind, e.id)
  if (!e.gaveUp) recent.value = { ...recent.value, [key]: { at: Date.now(), count: (recent.value[key]?.count ?? 0) + 1, removed: !!e.removed } }
  const next = { ...limits.value }
  if (l) next[key] = l
  else delete next[key]
  limits.value = next
}

function clear(kind: RestartLimit['kind'], id: string): void {
  const key = keyOf(kind, id)
  if (!limits.value[key]) return
  const next = { ...limits.value }
  delete next[key]
  limits.value = next
}

/**
 * Start again: satu permintaan per target. `start` mengembalikan galat
 * (string) atau null. Berhasil = kartu hilang; gagal = penyebab diperbarui.
 */
async function startAgain(kind: RestartLimit['kind'], id: string, start: () => Promise<string | null>): Promise<void> {
  const key = keyOf(kind, id)
  const l = limits.value[key]
  if (!l || l.busy) return
  limits.value = { ...limits.value, [key]: { ...l, busy: true } }
  const error = await start().catch((e) => String(e))
  const now = limits.value[key]
  if (!now) return
  if (error === null) clear(kind, id)
  else limits.value = { ...limits.value, [key]: { ...now, busy: false, cause: `Start again failed: ${error}` } }
}

export function useRestartLimits() {
  function forget(kind: RestartLimit['kind'], id: string): void {
    const { [keyOf(kind, id)]: _gone, ...rest } = recent.value
    recent.value = rest
  }
  return { limits, recent, forget, receive, clear, startAgain }
}
