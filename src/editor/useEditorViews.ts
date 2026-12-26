import { computed, markRaw, reactive, ref, watch } from 'vue'
import { Compartment, EditorState, Prec, type Extension, type Text } from '@codemirror/state'
import {
  EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter,
  highlightSpecialChars, drawSelection, dropCursor, rectangularSelection, crosshairCursor,
  type ViewUpdate,
} from '@codemirror/view'
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands'
import { bracketMatching, foldGutter, foldKeymap, indentOnInput } from '@codemirror/language'
import { searchKeymap, highlightSelectionMatches, gotoLine, openSearchPanel } from '@codemirror/search'
import { autocompletion, closeBrackets, closeBracketsKeymap, completionKeymap } from '@codemirror/autocomplete'
import { indentUnit } from '@codemirror/language'
import { hideTinker } from './tinker'
import { kovaTheme, kovaHighlight } from './theme'
import { diagnosticTooltip } from './diagnosticTooltip'
import { documentSymbols } from './lsp'
import { editorSettings, setEditorSetting } from './settings'
import { dirName } from './paths'
import { chainAt, normalize, type Sym } from './symbols'
import type { Group, Tab } from './editorTypes'
import type { EditorModel } from './useEditorModel'

interface Callbacks {
  scheduleBackup: () => void
  scheduleBulb: () => void
  moveBulb: () => void
  saveOnFocusChange: () => void
  globalKey: (event: KeyboardEvent) => boolean
  canFix: () => boolean
  quickFix: () => void
}

export function useEditorViews(model: EditorModel, callbacks: Callbacks) {
  const { groups, fg, focused, cursor, activeOf, groupOfView, docOf, termPanel, editTick } = model
  const { scheduleBackup, scheduleBulb, moveBulb, saveOnFocusChange, globalKey } = callbacks

  const wrapComp = new Compartment()
  const styleComp = new Compartment()
  const wrap = computed(() => editorSettings.wordWrap)
  /** Ukuran huruf dan indent dari Settings › Editor. */
  function styleExt(): Extension {
    const unit = editorSettings.insertSpaces ? ' '.repeat(editorSettings.tabSize) : '\t'
    return [
      EditorView.theme({ '&.cm-editor': { fontSize: `${editorSettings.fontSize}px` }, '&.cm-editor .cm-scroller': { lineHeight: `${Math.round(editorSettings.fontSize * 1.54)}px` } }),
      EditorState.tabSize.of(editorSettings.tabSize),
      indentUnit.of(unit),
    ]
  }

  function updateCursor(state: EditorState): void {
    const r = state.selection.main
    const line = state.doc.lineAt(r.head)
    cursor.line = line.number
    cursor.col = r.head - line.from + 1
    cursor.sel = Math.abs(r.to - r.from)
  }

  function onUpdate(u: ViewUpdate): void {
    const g = groupOfView(u.view)
    const t = g && activeOf(g)
    if (!t) return
    if (u.docChanged) {
      t.dirty = !u.state.doc.eq(t.saved)
      if (!t.dirty) t.restored = false
      if (t.preview) t.preview = false
      scheduleBackup()
      editTick.value++
    }
    if ((u.docChanged || u.selectionSet) && g === focused.value) {
      updateCursor(u.state)
      scheduleBulb()
    }
    if (u.geometryChanged) moveBulb()
    if (u.docChanged || u.selectionSet) setCrumbPos(g, u.state)
    if (u.docChanged) scheduleSymbols(t)
  }

  function extensions(lang: Extension, readonly: boolean, lsp: Extension = []): Extension[] {
    return [
      lineNumbers(), highlightActiveLineGutter(), highlightSpecialChars(), history(), foldGutter(), drawSelection(),
      dropCursor(), EditorState.allowMultipleSelections.of(true), indentOnInput(), bracketMatching(), closeBrackets(),
      autocompletion(), rectangularSelection(), crosshairCursor(), highlightActiveLine(), highlightSelectionMatches(),
      Prec.highest(keymap.of([{ any: (_v, e) => globalKey(e) }])),
      keymap.of([
        // Pintasan VS Code yang berbeda dari default CodeMirror.
        { key: 'Mod-g', run: gotoLine },
        { key: 'Mod-h', run: openSearchPanel },
        ...closeBracketsKeymap, ...defaultKeymap, ...searchKeymap, ...historyKeymap, ...foldKeymap, ...completionKeymap,
        indentWithTab,
      ]),
      kovaTheme, kovaHighlight, lang, wrapComp.of(wrap.value ? EditorView.lineWrapping : []), styleComp.of(styleExt()),
      EditorState.readOnly.of(readonly), lsp, diagnosticTooltip(callbacks.canFix, callbacks.quickFix),
      EditorView.contentAttributes.of({ 'aria-label': 'Editor' }),
      EditorView.updateListener.of(onUpdate),
      EditorView.domEventObservers({ scroll: moveBulb }),
    ]
  }
  const emptyState = () => EditorState.create({ doc: '', extensions: [kovaTheme, EditorState.readOnly.of(true)] })

  function mountHost(g: Group, el: unknown): void {
    if (!(el instanceof HTMLElement) || g.view) return
    g.view = markRaw(new EditorView({ parent: el, state: activeOf(g)?.state ?? emptyState() }))
  }

  function stash(g: Group): void {
    const t = activeOf(g)
    if (t && g.view) t.state = markRaw(g.view.state)
  }
  function activate(gi: number, i: number, focus = true): void {
    const g = groups.value[gi]
    if (!g) return
    hideTinker()
    if (i !== g.active) saveOnFocusChange()
    fg.value = gi
    const t = g.tabs[i]
    if (i !== g.active || g.view?.state !== t?.state) {
      stash(g)
      g.active = i
      if (t && g.view) {
        g.view.setState(t.state)
        g.view.dispatch({ effects: [wrapComp.reconfigure(wrap.value ? EditorView.lineWrapping : []), styleComp.reconfigure(styleExt())] })
      }
    }
    if (t) {
      updateCursor(g.view?.state ?? t.state)
      setCrumbPos(g, g.view?.state ?? t.state)
      scheduleSymbols(t, 50)
    }
    if (focus) g.view?.focus()
  }

  // Simbol (Quick Open @, breadcrumbs)
  const symCache = new Map<string, { doc: Text; tree: Sym[] | null }>()
  const symTick = ref(0)
  const symTimers = new Map<string, number>()
  function scheduleSymbols(t: Tab, ms = 700): void {
    if (!t.server) return
    window.clearTimeout(symTimers.get(t.path))
    symTimers.set(t.path, window.setTimeout(() => void loadSymbols(t), ms))
  }
  async function loadSymbols(t: Tab): Promise<Sym[] | null> {
    const doc = docOf(t).doc
    const hit = symCache.get(t.path)
    if (hit && hit.doc === doc) return hit.tree
    let tree: Sym[] | null = null
    try {
      const res = await documentSymbols(t.path)
      tree = res === null ? null : normalize(res)
    } catch { tree = null }
    symCache.set(t.path, { doc, tree })
    symTick.value++
    return tree
  }
  const crumbPos = reactive(new Map<number, { line: number; character: number }>())
  function setCrumbPos(g: Group, st: EditorState): void {
    const head = st.selection.main.head
    const line = st.doc.lineAt(head)
    crumbPos.set(g.key, { line: line.number - 1, character: head - line.from })
  }
  function crumbSymbols(g: Group): Sym[] {
    void symTick.value
    const t = activeOf(g)
    const pos = crumbPos.get(g.key)
    const tree = t && symCache.get(t.path)?.tree
    return tree && pos ? chainAt(tree, pos) : []
  }
  function crumbDirs(t: Tab): { name: string; path: string }[] {
    const parts = t.rel.split('/')
    const out: { name: string; path: string }[] = []
    let p = t.path
    for (let i = parts.length - 1; i >= 0; i--) {
      out.unshift({ name: parts[i], path: p })
      p = dirName(p)
    }
    return out
  }

  function toggleWrap(): void {
    setEditorSetting('wordWrap', !editorSettings.wordWrap)
  }
  // Settings berubah (di sini atau di jendela utama): terapkan ke semua view.
  watch(() => [editorSettings.wordWrap, editorSettings.fontSize, editorSettings.tabSize, editorSettings.insertSpaces], () => {
    for (const g of groups.value) {
      g.view?.dispatch({ effects: [wrapComp.reconfigure(wrap.value ? EditorView.lineWrapping : []), styleComp.reconfigure(styleExt())] })
    }
    termPanel.value?.setFontSize(editorSettings.fontSize)
  })

  return {
     extensions, emptyState, mountHost, stash, activate, symCache, symTick, scheduleSymbols,
    loadSymbols, crumbPos, crumbSymbols, crumbDirs, toggleWrap,
  }
}

export type EditorViews = ReturnType<typeof useEditorViews>
