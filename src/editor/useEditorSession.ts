import { onBeforeUnmount, watch } from 'vue'
import { backupPut, backupDrop, backupList } from './api'
import type { EditorModel } from './useEditorModel'
import type { EditorViews } from './useEditorViews'
import type { EditorFiles } from './useEditorFiles'

interface Callbacks {
  closeGroup: (group: number) => void
}

export function useEditorSession(model: EditorModel, views: EditorViews, files: EditorFiles, callbacks: Callbacks) {
  const { roots, groups, fg, allTabs, locate, tabByPath, docOf, replaceDoc, ensureGroups } = model
  const { activate } = views
  const { openFile } = files
  const { closeGroup } = callbacks

  // ---------- cadangan file belum disimpan dan hot exit
  let backupTimer = 0
  function scheduleBackup(): void {
    window.clearTimeout(backupTimer)
    backupTimer = window.setTimeout(() => void writeBackups(), 1000)
  }
  async function writeBackups(): Promise<void> {
    window.clearTimeout(backupTimer)
    for (const t of allTabs.value) {
      if (!t.dirty) continue
      const st = docOf(t)
      await backupPut({ path: t.path, text: st.doc.toString(), eol: t.eol, bom: t.bom, encoding: t.encoding, mtime: t.mtime }).catch(() => {})
    }
  }
  /** Saat jendela dibuka atau dimuat ulang setelah crash: kembalikan isi tab. */
  async function restoreBackups(): Promise<void> {
    let list
    try { list = await backupList() } catch { return }
    for (const b of list) {
      await openFile(b.path, { focus: false })
      const t = tabByPath(b.path)
      if (!t) continue
      if (b.encoding && b.encoding !== t.encoding) t.encoding = b.encoding
      const st = docOf(t)
      if (st.doc.toString() === b.text) {
        void backupDrop(b.path).catch(() => {})
        continue
      }
      replaceDoc(t, b.text)
      t.dirty = true
      t.preview = false
      t.bom = b.bom
      t.eol = b.eol
      if (b.mtime !== null && t.mtime !== b.mtime) {
        t.banner = { kind: 'changed', text: `${t.name}: unsaved changes are back, and the file also changed on disk. Saving will ask which version to keep.` }
        t.mtime = b.mtime
      } else {
        t.banner = { kind: 'restored', text: `Unsaved changes to ${t.name} are back from your last session. Nothing was written to the file yet.` }
      }
    }
  }

  // Sesi per folder: tab yang terbuka dibuka lagi saat jendela dibuka.
  interface Session { groups: { tabs: string[]; active: number }[]; focused: number }
  const sessionKey = () => `kova.editor.session:${[...roots.value].sort().join('|').toLowerCase()}`
  function saveSession(): void {
    const s: Session = { groups: groups.value.map((g) => ({ tabs: g.tabs.filter((t) => !t.preview || t.dirty).map((t) => t.path), active: g.active })), focused: fg.value }
    try { localStorage.setItem(sessionKey(), JSON.stringify(s)) } catch { /* tanpa storage */ }
  }
  async function restoreSession(): Promise<void> {
    let s: Session | null = null
    try { s = JSON.parse(localStorage.getItem(sessionKey()) ?? 'null') } catch { s = null }
    if (!s?.groups?.length) return
    const list = s.groups.filter((g) => g.tabs.length).slice(0, 2)
    if (list.length > 1) await ensureGroups(2)
    for (let gi = 0; gi < list.length; gi++) {
      for (const p of list[gi].tabs) await openFile(p, { focus: false, group: gi })
    }
    for (let gi = list.length - 1; gi >= 0; gi--) {
      const t = list[gi].tabs[list[gi].active]
      const at = t ? locate(t) : null
      if (at) activate(at.gi, at.i, false)
    }
    if (groups.value[1] && !groups.value[1].tabs.length) closeGroup(1)
  }
  let sessionTimer = 0
  watch(() => [allTabs.value.map((t) => t.path + (t.preview ? '?' : '')).join('|'), fg.value], () => {
    window.clearTimeout(sessionTimer)
    sessionTimer = window.setTimeout(saveSession, 500)
  })
  onBeforeUnmount(() => window.clearTimeout(backupTimer))

  return {
    scheduleBackup, writeBackups, restoreBackups, saveSession, restoreSession,
  }
}

export type EditorSession = ReturnType<typeof useEditorSession>
