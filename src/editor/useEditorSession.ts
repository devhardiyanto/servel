import { onBeforeUnmount, watch } from 'vue'
import { backupList } from './api'
import { dropBackup, dropObsolete, holdBackup, putBackup, type BackupFailure } from './backups'
import { baseName } from './paths'
import { editorSettings } from './settings'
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
  const dirtyTabs = () => allTabs.value.filter((t) => t.dirty)
  let warned = false
  /** Kegagalan disebut sekali, sampai cadangan berhasil lagi. */
  async function timedBackup(): Promise<void> {
    // Cadangan usang yang gagal dihapus dicoba lagi berikutnya, dan ditanyakan saat menutup.
    const bad = (await writeBackups()).find((b) => !b.stale)
    if (bad && !warned) toast(`Kova couldn't back up ${baseName(bad.path)}: ${bad.reason.replace(/\.$/, '')}. Save it before you close the window.`)
    warned = !!bad
  }
  /** Samakan cadangan di disk dengan file yang belum disimpan. Hasilnya yang gagal. */
  async function writeBackups(): Promise<BackupFailure[]> {
    window.clearTimeout(backupTimer)
    const written = new Set<string>()
    const done = await Promise.all(dirtyTabs().map((t) => {
      const { path } = t
      // Saat gilirannya tiba tab bisa sudah bersih, dipindah, atau ditutup.
      return putBackup(path, () => {
        if (t.path !== path || !dirtyTabs().includes(t)) return null
        written.add(path)
        return { path, text: docOf(t).doc.toString(), eol: t.eol, bom: t.bom, encoding: t.encoding, mtime: t.mtime }
      })
    }))
    const failed = done.filter((x) => x !== null)
    return failed.length ? failed : dropObsolete(dirtyTabs().map((t) => t.path), written)
  }
  /** Saat jendela dibuka atau dimuat ulang setelah crash: kembalikan isi tab. */
  async function restoreBackups(): Promise<void> {
    let list
    try { list = await backupList() } catch { return }
    for (const b of list) {
      await openFile(b.path, { focus: false })
      const t = tabByPath(b.path)
      if (!t) continue
      holdBackup(b.path)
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
    if (!s?.groups?.length || !editorSettings.openLastFiles) {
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
