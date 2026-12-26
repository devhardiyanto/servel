// State Artisan bersama: palet memilih perintah, modal menampilkan form dan
// output (canvas ND1, ND2). Daftar perintah di-cache Rust per project.
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { ArtisanCmd } from '@/utils/artisan'
import type { Project } from '@/types/mise'

export interface ArtisanList { commands: ArtisanCmd[]; cached: boolean }

const lists = ref<Record<string, ArtisanCmd[]>>({})
const loading = ref<string | null>(null)
const errors = ref<Record<string, string>>({})
/** Modal yang terbuka: project dan perintahnya. */
const target = ref<{ project: Project; cmd: ArtisanCmd; runNow?: boolean } | null>(null)

const RECENT_KEY = (id: string) => `kova.artisan.recent.${id}`

export function useArtisan() {
  async function load(project: Project, refresh = false): Promise<void> {
    if (!refresh && lists.value[project.id]) return
    loading.value = project.id
    errors.value = { ...errors.value, [project.id]: '' }
    try {
      const r = await invoke<ArtisanList>('artisan_list', { projectId: project.id, refresh })
      lists.value = { ...lists.value, [project.id]: r.commands }
    } catch (e) {
      errors.value = { ...errors.value, [project.id]: String(e) }
    } finally {
      loading.value = null
    }
  }

  function recent(projectId: string): { name: string; at: number; code: number | null }[] {
    try {
      return JSON.parse(localStorage.getItem(RECENT_KEY(projectId)) ?? '[]')
    } catch {
      return []
    }
  }

  function remember(projectId: string, name: string, code: number | null): void {
    const list = [{ name, at: Date.now(), code }, ...recent(projectId).filter((r) => r.name !== name)].slice(0, 5)
    try { localStorage.setItem(RECENT_KEY(projectId), JSON.stringify(list)) } catch { /* tanpa storage */ }
  }

  return { lists, loading, errors, target, load, recent, remember }
}
