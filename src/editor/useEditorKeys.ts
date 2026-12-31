import { nextTick } from 'vue'
import { chord } from './keys'
import type { EditorModel } from './useEditorModel'
import type { EditorViews } from './useEditorViews'
import type { EditorTools } from './useEditorTools'
import type { EditorSave } from './useEditorSave'
import type { EditorTabs } from './useEditorTabs'
import type { EditorPanels } from './useEditorPanels'
import type { EditorPalette } from './useEditorPalette'

export function useEditorKeys(
  model: EditorModel, views: EditorViews, tools: EditorTools, persistence: EditorSave,
  tabs: EditorTabs, panels: EditorPanels, palette: EditorPalette, openRecent: () => Promise<void>,
) {
  const {
    groups, fg, focused, current, activeOf, side, panelOpen, togglePanel, toggleTerminal, newTerminal,
    settingsOpen,
  } = model
  const { activate, toggleWrap } = views
  const { formatTab, renameSymbol, showCodeActions } = tools
  const { save, saveAs, saveAll } = persistence
  const { closeTab, splitEditor, focusGroup } = tabs
  const { focusTree, showSearch, openTinkerHere } = panels
  const { openQuick } = palette

  // Pintasan jendela (fase bubble, setelah CodeMirror)
  let chordK = 0
  /** Pintasan jendela. Dipanggil dari window (fokus di luar editor) dan dari
   * keymap CodeMirror berprioritas tertinggi, supaya CodeMirror tidak lebih
   * dulu menangkap mis. Ctrl Shift F sebagai Ctrl F. */
  function globalKey(e: KeyboardEvent): boolean {
    if (e.type !== 'keydown') return false
    const c = chord(e)
    if (chordK && Date.now() - chordK < 1500) {
      chordK = 0
      if (c === 'S' || c === 'Ctrl+S') { void saveAll(); return true }
    }
    const g = focused.value
    const map: Record<string, () => void> = {
      'Ctrl+S': () => void save(),
      'Ctrl+Shift+S': () => { if (current.value) void saveAs(current.value) },
      'Ctrl+R': () => void openRecent(),
      'Ctrl+P': () => openQuick(),
      'Ctrl+Shift+P': () => openQuick('>'),
      'F1': () => openQuick('>'),
      'Ctrl+W': () => void closeTab(),
      'Ctrl+F4': () => void closeTab(),
      'Alt+Z': toggleWrap,
      'Ctrl+Shift+E': focusTree,
      'Ctrl+Shift+F': () => showSearch(),
      'Ctrl+Shift+H': () => showSearch(true),
      'Ctrl+Shift+O': () => openQuick('@'),
      'Ctrl+\\': () => void splitEditor(),
      'Ctrl+1': () => void focusGroup(0),
      'Ctrl+2': () => void focusGroup(1),
      'Ctrl+Tab': () => g.tabs.length && activate(fg.value, (g.active + 1) % g.tabs.length),
      'Ctrl+Shift+Tab': () => g.tabs.length && activate(fg.value, (g.active - 1 + g.tabs.length) % g.tabs.length),
      'Ctrl+K': () => { chordK = Date.now() },
      ...(inEditor(e) ? {
        'F2': () => void renameSymbol(),
        'Ctrl+.': () => void showCodeActions(),
        'Alt+Shift+F': () => { if (current.value) void formatTab(current.value, false) },
      } : {}),
      'Ctrl+Shift+M': () => togglePanel('problems'),
      'Ctrl+,': () => { settingsOpen.value = true },
      'F6': () => cycleParts(false),
      'Shift+F6': () => cycleParts(true),
      'Ctrl+Shift+U': () => togglePanel('output'),
      'Ctrl+`': toggleTerminal,
      'Ctrl+Shift+`': newTerminal,
      'Ctrl+Alt+T': openTinkerHere,
    }
    const fn = map[c]
    if (!fn) return false
    fn()
    return true
  }
  /** Keyboard di strip tab: panah kiri/kanan, Home/End, Enter, Delete. */
  function tabKey(e: KeyboardEvent, gi: number, i: number): void {
    const g = groups.value[gi]
    const n = g.tabs.length
    let j = -1
    if (e.key === 'ArrowRight') j = (i + 1) % n
    else if (e.key === 'ArrowLeft') j = (i - 1 + n) % n
    else if (e.key === 'Home') j = 0
    else if (e.key === 'End') j = n - 1
    else if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); activate(gi, i); return }
    else if (e.key === 'Delete') { e.preventDefault(); void closeTab(gi, i); return }
    if (j < 0) return
    e.preventDefault()
    activate(gi, j, false)
    void nextTick(() => document.querySelector<HTMLElement>(`[data-tab="${g.key}-${j}"]`)?.focus())
  }
  /** F6 / Shift F6: pindah fokus antar bagian (side bar, editor, panel). */
  function cycleParts(back: boolean): void {
    const parts: (() => boolean)[] = [
      () => { const el = document.querySelector<HTMLElement>(side.value === 'explorer' ? '.kx-row[tabindex="0"]' : side.value === 'outline' ? '.ko-row[tabindex="0"]' : side.value === 'kova' ? '.kv button' : '.ks-in'); el?.focus(); return !!el },
      () => { const v = focused.value.view; if (activeOf(focused.value) && v) { v.focus(); return true } return false },
      () => { if (!panelOpen.value) return false; const el = document.querySelector<HTMLElement>('.ke-pt[aria-selected="true"]'); el?.focus(); return !!el },
    ]
    const a = document.activeElement
    let cur = a?.closest('.ke-side') ? 0 : a?.closest('.ke-panel') ? 2 : 1
    for (let k = 0; k < parts.length; k++) {
      cur = (cur + (back ? -1 : 1) + parts.length) % parts.length
      if (parts[cur]()) return
    }
  }
  /** Pintasan khusus editor (F2, Ctrl ., format) hanya saat fokus di editor. */
  function inEditor(e: KeyboardEvent): boolean {
    return e.target instanceof HTMLElement && !!e.target.closest('.cm-editor')
  }
  /** Tab di dalam dialog tidak keluar dari dialog (fokus berputar). */
  function trapTab(e: KeyboardEvent): boolean {
    if (e.key !== 'Tab') return false
    const dialogs = document.querySelectorAll<HTMLElement>('.ke-scrim [role="dialog"], .ke-scrim [role="alertdialog"]')
    const d = dialogs[dialogs.length - 1]
    if (!d) return false
    const list = Array.from(d.querySelectorAll<HTMLElement>('button:not([disabled]), input:not([disabled]), select, [tabindex="0"]'))
    if (!list.length) return false
    const i = list.indexOf(document.activeElement as HTMLElement)
    const next = i < 0 ? list[0] : e.shiftKey ? (i === 0 ? list[list.length - 1] : null) : (i === list.length - 1 ? list[0] : null)
    if (!next) return false
    next.focus()
    return true
  }
  function onKey(e: KeyboardEvent): void {
    if (trapTab(e)) { e.preventDefault(); return }
    if (!e.defaultPrevented && globalKey(e)) e.preventDefault()
  }

  return {
    globalKey, tabKey, onKey,
  }
}

export type EditorKeys = ReturnType<typeof useEditorKeys>
