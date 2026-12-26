import { onBeforeUnmount, watch } from 'vue'
import { backupList } from './api'
import { dropBackup, putBackup, type BackupFailure } from './backups'
import { baseName } from './paths'
import type { EditorModel } from './useEditorModel'
import type { EditorViews } from './useEditorViews'
import type { EditorFiles } from './useEditorFiles'

interface Callbacks {
  closeGroup: (group: number) => void
}

export function useEditorSession(model: EditorModel, views: EditorViews, files: EditorFiles, callbacks: Callbacks) {
  const { roots, groups, fg, allTabs, locate, tabByPath, docOf, replaceDoc, ensureGroups, recentPaths, toast } = model
  const { activate } = views
  const { openFile } = files
  const { closeGroup } = callbacks

  // Cadangan file belum disimpan dan hot exit
  let backupTimer = 0
  function scheduleBackup(): void {
    window.clearTimeout(backupTimer)
    backupTimer = window.setTimeout(() => void timedBackup(), 1000)
  }
  let warned = false
  /** Kegagalan disebut sekali, sampai cadangan berhasil lagi. */
  async function timedBackup(): Promise<void> {
    const [bad] = await writeBackups()
    if (bad && !warned) toast(`Kova couldn't back up ${baseName(bad.path)}: ${bad.reason.replace(/\.$/, '')}. Save it before you close the window.`)
    warned = !!bad
  }
  /** Tulis cadangan semua file yang belum disimpan. Hasilnya yang gagal. */
  async function writeBackups(): Promise<BackupFailure[]> {
    window.clearTimeout(backupTimer)
    const done = await Promise.all(allTabs.value.filter((t) => t.dirty).map((t) => putBackup(t.path, () => (
      t.dirty ? { path: t.path, text: docOf(t).doc.toString(), eol: t.eol, bom: t.bom, encoding: t.encoding, mtime: t.mtime } : null
    ))))
    return done.filter((x) => x !== null)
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
        void dropBackup(b.path)
        continue
      }
      replaceDoc(t, b.text)
      t.dirty = true
      t.preview = false
      t.bom = b.bom
      t.eol = b.eol
      if (b.mtime !== null && t.mtime !== b.mtime) {
        t.banner = { kind: 'changed', title: `${t.name} also changed on disk`, text: 'Your unsaved changes are back from the last session. Compare the two versions before you save.' }
        t.mtime = b.mtime
      } else {
        t.restored = true
      }
    }
  }

  // Sesi per folder: tab yang terbuka dibuka lagi saat jendela dibuka.
  interface Session { groups: { tabs: string[]; active: number }[]; focused: number; recent?: string[] }
  const sessionKey = () => `kova.editor.session:${[...roots.value].sort().join('|').toLowerCase()}`
  function saveSession(): void {
    const s: Session = { groups: groups.value.map((g) => ({ tabs: g.tabs.filter((t) => !t.preview || t.dirty).map((t) => t.path), active: g.active })), focused: fg.value, recent: recentPaths.value }
    try { localStorage.setItem(sessionKey(), JSON.stringify(s)) } catch { /* tanpa storage */ }
  }
  async function restoreSession(): Promise<void> {
    let s: Session | null = null
    try { s = JSON.parse(localStorage.getItem(sessionKey()) ?? 'null') } catch { s = null }
    const recent = (s?.recent ?? []).filter((p) => typeof p === 'string')
    if (!s?.groups?.length) {
      recentPaths.value = recent
      return
    }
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
    if (recent.length) recentPaths.value = recent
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
