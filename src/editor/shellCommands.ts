// Perintah palet tambahan untuk menu bar (KE1 K1): Edit, Selection, dan dev
// server project. Perintah edit bekerja pada editor grup yang fokus.
import type { EditorView } from '@codemirror/view'
import {
  addCursorAbove, addCursorBelow, copyLineDown, copyLineUp, moveLineDown, moveLineUp, redo, selectAll, selectLine,
  selectParentSyntax, toggleComment, undo,
} from '@codemirror/commands'
import { openSearchPanel, selectNextOccurrence } from '@codemirror/search'
import type { ShellCmd } from './menus'
import { dev, isRunning, openDev, restartDev, startDev, stopDev } from './devServer'

interface Ctx {
  /** View CodeMirror grup yang fokus, bila ada file terbuka. */
  view: () => EditorView | null
  toast: (text: string) => void
}

function errText(e: unknown): string {
  return e instanceof Error ? e.message : String(e)
}

export function shellCommands(ctx: Ctx): ShellCmd[] {
  /** Jalankan perintah CodeMirror pada editor yang fokus. */
  const cm = (fn: (v: EditorView) => boolean) => () => {
    const v = ctx.view()
    if (!v) { ctx.toast('Open a file first.'); return }
    v.focus()
    fn(v)
  }
  const selected = (v: EditorView) => v.state.selection.ranges.filter((r) => !r.empty).map((r) => v.state.sliceDoc(r.from, r.to)).join('\n')
  const copy = async (cut: boolean) => {
    const v = ctx.view()
    if (!v) return
    const text = selected(v)
    if (!text) return
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      ctx.toast("Couldn't copy to the clipboard.")
      return
    }
    if (cut && !v.state.readOnly) v.dispatch(v.state.replaceSelection(''))
    v.focus()
  }
  const paste = async () => {
    const v = ctx.view()
    if (!v || v.state.readOnly) return
    try {
      const text = await navigator.clipboard.readText()
      v.dispatch(v.state.replaceSelection(text))
      v.focus()
    } catch {
      ctx.toast("Couldn't read the clipboard. Use Ctrl V in the editor.")
    }
  }
  const devCmd = (fn: () => Promise<void>, done?: string) => async () => {
    try {
      await fn()
      if (done) ctx.toast(done)
    } catch (e) {
      ctx.toast(errText(e))
    }
  }
  return [
    { label: 'Edit: Undo', keys: 'Ctrl Z', run: cm(undo) },
    { label: 'Edit: Redo', keys: 'Ctrl Y', run: cm(redo) },
    { label: 'Edit: Cut', keys: 'Ctrl X', run: () => copy(true) },
    { label: 'Edit: Copy', keys: 'Ctrl C', run: () => copy(false) },
    { label: 'Edit: Paste', keys: 'Ctrl V', run: paste },
    { label: 'Edit: Find', keys: 'Ctrl F', run: cm(openSearchPanel) },
    { label: 'Edit: Replace', keys: 'Ctrl H', run: cm(openSearchPanel) },
    { label: 'Edit: Toggle Line Comment', keys: 'Ctrl /', run: cm(toggleComment) },
    { label: 'Selection: Select All', keys: 'Ctrl A', run: cm(selectAll) },
    { label: 'Selection: Expand Selection', keys: 'Ctrl I', run: cm(selectParentSyntax) },
    { label: 'Selection: Select Line', keys: 'Alt L', run: cm(selectLine) },
    { label: 'Selection: Copy Line Up', keys: 'Shift Alt Up', run: cm(copyLineUp) },
    { label: 'Selection: Copy Line Down', keys: 'Shift Alt Down', run: cm(copyLineDown) },
    { label: 'Selection: Move Line Up', keys: 'Alt Up', run: cm(moveLineUp) },
    { label: 'Selection: Move Line Down', keys: 'Alt Down', run: cm(moveLineDown) },
    { label: 'Selection: Add Cursor Above', keys: 'Ctrl Alt Up', run: cm(addCursorAbove) },
    { label: 'Selection: Add Cursor Below', keys: 'Ctrl Alt Down', run: cm(addCursorBelow) },
    { label: 'Selection: Add Next Occurrence', keys: 'Ctrl D', run: cm(selectNextOccurrence) },
    { label: 'Kova: Start Dev Server', run: devCmd(startDev) },
    { label: 'Kova: Restart Dev Server', keys: 'Ctrl Alt R', run: devCmd(async () => (isRunning(dev.state) ? restartDev() : startDev())) },
    { label: 'Kova: Stop Dev Server', run: devCmd(stopDev) },
    { label: 'Kova: Open Dev Server in Browser', run: devCmd(openDev) },
  ]
}
