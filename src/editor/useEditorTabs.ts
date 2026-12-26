import { ref, toRaw } from 'vue'
import { dropBackup } from './backups'
import { lspClosed } from './lsp'
import { createTaskQueue } from './taskQueue'
import type { Tab } from './editorTypes'
import type { EditorModel } from './useEditorModel'
import type { EditorViews } from './useEditorViews'
import type { EditorSave } from './useEditorSave'

export function useEditorTabs(model: EditorModel, views: EditorViews, persistence: EditorSave) {
  const { explorer, groups, fg, focused, locate, toast, menu, ensureGroups } = model
  const { emptyState, stash, activate } = views
  const { save, saving, settled } = persistence

  // Tutup tab dan jendela
  type Answer = 'save' | 'discard' | 'cancel'
  interface Ask { title: string; body: string; files: string[]; resolve: (r: Answer) => void }
  const asking = ref<Ask | null>(null)
  // Satu dialog pada satu waktu; tab lain menunggu gilirannya.
  const dialogs = createTaskQueue<'ask'>()
  /** `clean`: saat gilirannya tiba tab sudah tersimpan, jadi tidak perlu bertanya. */
  function askSave(t: Tab): Promise<Answer | 'clean'> {
    return dialogs.run('ask', () => {
      if (!t.dirty) return 'clean'
      return new Promise<Answer>((resolve) => {
        asking.value = { title: `Save changes to ${t.name}?`, body: "Don't save discards the changes in this file.", files: [], resolve }
      })
    })
  }
  function answer(r: Answer): void {
    const a = asking.value
    asking.value = null
    a?.resolve(r)
    if (r === 'cancel') focused.value.view?.focus()
  }

  /** Tab yang sedang menunggu Save atau jawaban; Ctrl W kedua diabaikan. */
  const closing = new Set<Tab>()
  async function closeTab(gi = fg.value, i = groups.value[gi]?.active ?? -1): Promise<void> {
    const g = groups.value[gi]
    const t = g?.tabs[i]
    if (!g || !t || closing.has(toRaw(t))) return
    closing.add(toRaw(t))
    try {
      if (!(await readyToClose(t))) return
    } finally { closing.delete(toRaw(t)) }
    // Tab lain bisa berpindah selama menunggu.
    const at = locate(t.path)
    if (at) removeTab(at.gi, at.i)
  }
  /** `false`: pengguna membatalkan, atau Save gagal. */
  async function readyToClose(t: Tab): Promise<boolean> {
    if (saving(t)) await settled(t)
    // Diulang: yang diketik selama Save berjalan belum ikut tertulis.
    while (t.dirty) {
      const r = await askSave(t)
      if (r === 'cancel') return false
      if (r === 'save' && !(await save(t))) return false
      if (r === 'discard') {
        void dropBackup(t.path)
        break
      }
    }
    return true
  }
  function removeTab(gi: number, i: number): void {
    const g = groups.value[gi]
    const t = g.tabs[i]
    const wasActive = i === g.active
    if (wasActive) stash(g)
    g.tabs.splice(i, 1)
    // Tab tidak terlihat lagi: tutup di server (yang tampil ditutup oleh plugin).
    if (!wasActive) lspClosed(t.path)
    else queueMicrotask(() => lspClosed(t.path))
    if (!g.tabs.length) {
      g.active = -1
      g.view?.setState(emptyState())
      if (groups.value.length > 1) closeGroup(gi)
      return
    }
    if (wasActive) {
      g.active = -1
      activate(gi, Math.min(i, g.tabs.length - 1))
    } else if (i < g.active) {
      g.active--
    }
  }
  function closeGroup(gi: number): void {
    const g = groups.value[gi]
    if (!g || groups.value.length < 2) return
    // Tab di grup ini pindah ke grup lain (tidak ada yang hilang).
    stash(g)
    const other = groups.value[gi === 0 ? 1 : 0]
    for (const t of g.tabs) other.tabs.push(t)
    g.view?.destroy()
    groups.value.splice(gi, 1)
    fg.value = 0
    const og = groups.value[0]
    if (og.active < 0 && og.tabs.length) activate(0, 0)
    else og.view?.focus()
  }

  function moveTab(from: number, i: number, to: number): void {
    const g = groups.value[from]
    const dest = groups.value[to]
    const t = g?.tabs[i]
    if (!t || !dest || from === to) return
    const wasActive = i === g.active
    if (wasActive) stash(g)
    g.tabs.splice(i, 1)
    if (wasActive) {
      g.active = -1
      if (g.tabs.length) activate(from, Math.min(i, g.tabs.length - 1), false)
      else g.view?.setState(emptyState())
    } else if (i < g.active) g.active--
    stash(dest)
    const at = dest.active >= 0 ? dest.active + 1 : dest.tabs.length
    dest.tabs.splice(at, 0, t)
    dest.active = -1
    activate(to, at)
  }
  /** Ctrl \\: pindahkan file aktif ke grup sebelah (satu file satu grup). */
  async function splitEditor(): Promise<void> {
    const from = fg.value
    const g = focused.value
    if (g.active < 0) {
      toast('Open a file first, then split.')
      return
    }
    await ensureGroups(2)
    moveTab(from, g.active, from === 0 ? 1 : 0)
  }
  async function moveToOther(): Promise<void> {
    await splitEditor()
  }
  async function focusGroup(gi: number): Promise<void> {
    if (gi >= groups.value.length) {
      await splitEditor()
      return
    }
    fg.value = gi
    const g = groups.value[gi]
    if (g.active >= 0) activate(gi, g.active)
    else g.view?.focus()
  }

  function tabMenu(ev: MouseEvent, gi: number, i: number): void {
    const t = groups.value[gi].tabs[i]
    menu.value = {
      x: ev.clientX, y: ev.clientY,
      items: [
        { label: 'Close', keys: 'Ctrl W', run: () => closeTab(gi, i) },
        { label: 'Close Others', run: () => closeOthers(gi, t) },
        { label: 'Close Saved', run: () => closeSaved(gi) },
        { sep: true, label: '' },
        { label: groups.value.length > 1 ? 'Move to Other Group' : 'Split Right', keys: 'Ctrl \\', run: async () => { await ensureGroups(2); moveTab(gi, i, gi === 0 ? 1 : 0) } },
        { sep: true, label: '' },
        { label: 'Copy Path', run: () => void navigator.clipboard.writeText(t.path) },
        { label: 'Copy Relative Path', run: () => void navigator.clipboard.writeText(t.rel) },
        { label: 'Reveal in Explorer', run: () => explorer.value?.reveal(t.path) },
      ],
    }
  }
  async function closeOthers(gi: number, keep: Tab): Promise<void> {
    const g = groups.value[gi]
    for (let i = g.tabs.length - 1; i >= 0; i--) if (g.tabs[i] !== keep) await closeTab(gi, i)
  }
  async function closeSaved(gi: number): Promise<void> {
    const g = groups.value[gi]
    for (let i = g.tabs.length - 1; i >= 0; i--) if (!g.tabs[i]?.dirty) await closeTab(gi, i)
  }

  return {
    asking, answer, closeTab, closeGroup, splitEditor, moveToOther, focusGroup, tabMenu,
  }
}

export type EditorTabs = ReturnType<typeof useEditorTabs>
