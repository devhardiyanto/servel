// Status workspace untuk panel grup (canvas W1), diperbarui setiap 5 detik selama
// panel terbuka. Hanya permintaan terakhir yang menulis hasil dan menjadwalkan lagi.
import { ref } from 'vue'
import { workspaceStatus, type WorkspaceStatus } from '@/editor/api'

const EVERY_MS = 5000

export function useWorkspaceStatus(folders: () => string[], projectIds: () => string[]) {
  const status = ref<WorkspaceStatus | null>(null)
  let timer: ReturnType<typeof setTimeout> | undefined
  let round = 0
  let disposed = false

  async function refresh(): Promise<void> {
    if (disposed) return
    const mine = ++round
    clearTimeout(timer)
    const next = document.hidden ? status.value : await workspaceStatus(folders(), projectIds()).catch(() => null)
    if (disposed || mine !== round) return
    status.value = next
    timer = setTimeout(() => void refresh(), EVERY_MS)
  }
  function dispose(): void {
    disposed = true
    clearTimeout(timer)
  }
  return { status, refresh, dispose }
}
