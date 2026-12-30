import { invoke } from '@tauri-apps/api/core'
import { errorText, openRecentItem } from './api'
import { samePath } from './paths'
import type { PickItem } from './QuickPick.vue'
import type { EditorModel } from './useEditorModel'

/** Item `editor_recent` (lihat recent.rs). */
export interface Recent { key: string; name: string; folders: string[]; workspace: boolean; exists: boolean; source: string | null }

/** Baris Open recent (canvas S3). Jendela ini sendiri tidak ditampilkan. */
export function recentRows(list: Recent[], here: string[]): PickItem[] {
  const current = (r: Recent) => r.folders.length === here.length && r.folders.every((f) => here.some((h) => samePath(f, h)))
  return list.filter((r) => !current(r)).map((r) => ({
    id: r.key,
    label: r.name,
    icon: !r.exists ? 'warning' : r.workspace ? 'layers' : 'folder',
    detail: !r.exists ? 'Folder not found · Remove from Recent' : r.workspace ? `workspace · ${r.folders.length} folders` : r.folders[0],
    muted: !r.exists,
  }))
}

/** File › Open Recent (Ctrl R): folder dan workspace yang pernah dibuka di Kova Editor. */
export function useEditorRecent(model: EditorModel) {
  const { roots, pick, toast } = model

  async function openRecent(): Promise<void> {
    let list: Recent[]
    try { list = await invoke<Recent[]>('editor_recent') } catch (e) { toast(`Couldn't read the recent folders: ${errorText(e)}`); return }
    const rows = recentRows(list, roots.value)
    if (!rows.length) {
      toast('No other recent folders yet. Folders and workspaces you open in Kova Editor are listed here.')
      return
    }
    const it = await pick(rows, 'Open a recent folder or workspace', 'Open recent')
    const r = list.find((x) => x.key === it?.id)
    if (!r) return
    try {
      if (r.exists) {
        await openRecentItem(r)
        return
      }
      await invoke('editor_recent_remove', { key: r.key })
      toast(`Removed ${r.name} from Recent.`)
      if (rows.length > 1) await openRecent()
    } catch (e) {
      toast(`Couldn't open ${r.name}: ${errorText(e)}`)
    }
  }

  return { openRecent }
}
