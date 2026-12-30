import { computed, markRaw, nextTick, ref, toRef, watch } from 'vue'
import { shellCommands } from './shellCommands'
import { type PickItem } from './QuickPick.vue'
import { useQuickExtras } from './quickPrefixes'
import { openTinker } from './tinker'
import { indexFiles, showMain, errorText } from './api'
import { rank } from './fuzzy'
import { restartServer, stopIdleServers } from './lsp'
import { baseName, placeOf } from './paths'
import { kindName } from './symbols'
import type { EditorModel } from './useEditorModel'
import type { EditorViews } from './useEditorViews'
import type { EditorFiles } from './useEditorFiles'
import type { EditorTools } from './useEditorTools'
import type { EditorSave } from './useEditorSave'
import type { EditorTabs } from './useEditorTabs'
import type { EditorPanels } from './useEditorPanels'

export function useEditorPalette(
  model: EditorModel, views: EditorViews, files: EditorFiles, tools: EditorTools,
  persistence: EditorSave, tabs: EditorTabs, panels: EditorPanels, openRecent: () => Promise<void>,
) {
  const {
    roots, multi, rootOf, relOf, explorer, fg, focused, current, recentPaths, activeOf, indexStale, side, searchPanel,
    togglePanel, toggleTerminal, newTerminal, toast, settingsOpen, qo, resolvePick,
  } = model
  const { toggleWrap } = views
  const { openFile, goLine } = files
  const { formatTab, renameSymbol, showCodeActions } = tools
  const { save, saveAs, saveAll, useDisk, chooseEncoding } = persistence
  const { closeTab, closeGroup, splitEditor, moveToOther, focusGroup } = tabs
  const {
    quickSyms, quickSymsBusy, loadQuickSymbols, focusTree, showOutline, showSearch, openTinkerHere,
    about, openGroup, showApplied, loadApplied, addFolderToWorkspace, importCodeWorkspace, runTask,
  } = panels

  /** Index Quick Open: path tampilan (dengan nama folder bila workspace) → path absolut. */
  const index = ref<string[] | null>(null)
  let indexAbs = new Map<string, string>()
  const indexing = ref(false)
  interface Cmd { label: string; keys?: string; run: () => void | Promise<void> }
  const commands: Cmd[] = [
    { label: 'File: Save', keys: 'Ctrl S', run: () => void save() },
    { label: 'Language Servers: Stop Idle', run: () => void stopIdleServers().then((n) => toast(n ? `Stopped ${n} idle language server${n === 1 ? '' : 's'}.` : 'No idle language servers: every running server has open files.')) },
    { label: 'File: Save As…', keys: 'Ctrl Shift S', run: () => { const t = current.value; if (t) void saveAs(t) } },
    { label: 'File: Save All', keys: 'Ctrl K S', run: saveAll },
    { label: 'File: New File…', run: () => explorer.value?.newFile() },
    { label: 'File: Open Recent…', keys: 'Ctrl R', run: () => openRecent() },
    { label: 'File: New Folder…', run: () => explorer.value?.newFolder() },
    { label: 'File: Reopen with Encoding', run: () => chooseEncoding('reopen') },
    { label: 'File: Save with Encoding', run: () => chooseEncoding('save') },
    { label: 'File: Revert File', run: () => { if (current.value) void useDisk(current.value) } },
    { label: 'File: Reveal Active File in Explorer', run: () => { if (current.value) void explorer.value?.reveal(current.value.path) } },
    { label: 'View: Close Editor', keys: 'Ctrl W', run: () => closeTab() },
    { label: 'Go to Line…', keys: 'Ctrl G', run: () => openQuick(':') },
    { label: 'Go to Symbol in Editor…', keys: 'Ctrl Shift O', run: () => openQuick('@') },
    { label: 'Search: Find in Files', keys: 'Ctrl Shift F', run: () => showSearch() },
    { label: 'Search: Replace in Files', keys: 'Ctrl Shift H', run: () => showSearch(true) },
    { label: 'View: Split Editor', keys: 'Ctrl \\', run: splitEditor },
    { label: 'View: Move Editor into Other Group', run: moveToOther },
    { label: 'View: Focus First Editor Group', keys: 'Ctrl 1', run: () => focusGroup(0) },
    { label: 'View: Focus Second Editor Group', keys: 'Ctrl 2', run: () => focusGroup(1) },
    { label: 'View: Close Editor Group', run: () => closeGroup(fg.value) },
    { label: 'View: Toggle Word Wrap', keys: 'Alt Z', run: toggleWrap },
    { label: 'Kova: Show main window', run: () => void showMain() },
    { label: 'Kova: Show Kova View', run: () => { side.value = 'kova' } },
    { label: 'Kova: New Tinker Scratch', keys: 'Ctrl Alt T', run: () => openTinkerHere() },
    { label: 'Explorer: Focus', keys: 'Ctrl Shift E', run: focusTree },
    { label: 'Explorer: Undo File Operation', run: () => explorer.value?.undo() },
    { label: 'View: Toggle Terminal', keys: 'Ctrl `', run: toggleTerminal },
    { label: 'Terminal: New Terminal', keys: 'Ctrl Shift `', run: newTerminal },
    { label: 'Kova: About Kova Editor', run: about },
    { label: 'Rename Symbol', keys: 'F2', run: renameSymbol },
    { label: 'Quick Fix…', keys: 'Ctrl .', run: () => showCodeActions() },
    { label: 'Format Document', keys: 'Shift Alt F', run: () => { if (current.value) void formatTab(current.value, false) } },
    { label: 'View: Toggle Problems', keys: 'Ctrl Shift M', run: () => togglePanel('problems') },
    { label: 'View: Show Output', keys: 'Ctrl Shift U', run: () => togglePanel('output') },
    { label: 'Language Server: Restart', run: () => { if (current.value?.server) void restartServer(current.value.server) } },
    { label: 'Tasks: Run Task…', run: runTask },
    { label: 'Workspaces: Open Kova Project Group…', run: openGroup },
    { label: 'Workspaces: Import .code-workspace (Preview)…', run: importCodeWorkspace },
    { label: 'Workspaces: Add Folder to Workspace…', run: () => void addFolderToWorkspace() },
    { label: 'Workspaces: What Was Applied (settings)', run: () => { void loadApplied().then(() => (showApplied.value = true)) } },
    { label: 'Preferences: Editor Settings', keys: 'Ctrl ,', run: () => { settingsOpen.value = true } },
    { label: 'View: Show Outline', run: () => showOutline() },
    ...shellCommands({ view: () => (activeOf(focused.value) ? focused.value.view : null), toast }),
  ]
  /** File yang terakhir dibuka di jendela ini, termasuk yang tab-nya sudah ditutup. */
  function recent(): PickItem[] {
    return recentPaths.value.slice(0, 8).map((p) => {
      const name = baseName(p)
      return { label: name, file: name, detail: placeOf(relOf(p), multi.value), group: 'recently opened', id: p, run: () => openFile(p) }
    })
  }
  // KE1 K2: `%`, `k `, `?` dan daftar prefix saat kosong (quickPrefixes.ts).
  const quickExtras = useQuickExtras(toRef(qo, 'text'), computed(() => qo.open && qo.mode === 'quick'), {
    openQuick,
    openFile: (path, line, col) => void openFile(path, { line, col }),
    rel: (p) => relOf(p),
    roots: () => roots.value,
    recent,
    openTinker,
    showSearch: (q) => { showSearch(); void nextTick(() => searchPanel.value?.focus(q, false)) },
    showKovaView: () => { side.value = 'kova' },
  })
  const quickItems = computed<PickItem[]>(() => {
    const t = qo.text
    if (qo.mode === 'pick') {
      const q = t.trim().toLowerCase()
      return q ? qo.items.filter((it) => (it.label + ' ' + (it.detail ?? '')).toLowerCase().includes(q)) : qo.items
    }
    const extra = quickExtras.items.value
    if (extra) return extra
    if (t.startsWith('>')) {
      const q = t.slice(1).trim().toLowerCase()
      return commands.filter((c) => c.label.toLowerCase().includes(q))
    }
    if (t.startsWith('@')) {
      const q = t.slice(1).trim().toLowerCase()
      const list = quickSyms.value ?? []
      return list
        .filter((f) => !q || f.sym.name.toLowerCase().includes(q))
        .slice(0, 300)
        .map((f) => ({ label: f.sym.name, detail: f.container, kind: kindName(f.sym.kind), run: () => goLine(f.sym.sel.start.line + 1, f.sym.sel.start.character + 1) }))
    }
    if (t.startsWith(':')) {
      const [ln, col] = t.slice(1).split(/[:,]/).map((x) => parseInt(x, 10))
      const label = Number.isFinite(ln) ? (Number.isFinite(col) ? `Go to line ${ln}, column ${col}` : `Go to line ${ln}`) : 'Type a line number'
      return [{ label, run: () => { if (Number.isFinite(ln)) goLine(ln, Number.isFinite(col) ? col : 1) } }]
    }
    if (!t.trim()) return recent()
    // `file:12` membuka file di baris 12.
    const m = /^(.*?):(\d+)(?::(\d+))?$/.exec(t.trim())
    const q = m ? m[1] : t
    const line = m ? parseInt(m[2], 10) : undefined
    const col = m?.[3] ? parseInt(m[3], 10) : undefined
    return rank(q, index.value ?? [], 40, multi.value && current.value ? `${baseName(rootOf(current.value.path))}/` : '').map((r) => ({
      label: baseName(r.path), file: baseName(r.path), detail: placeOf(r.path, multi.value), id: r.path,
      run: () => openFile(indexAbs.get(r.path) ?? r.path, { line, col }),
    }))
  })
  /** Baris petunjuk prefix hanya saat mencari nama file. */
  const quickHint = computed(() => qo.mode === 'quick' && /^[^>%@:?]/.test(qo.text) && quickItems.value.some((it) => it.file))
  const quickPlaceholder = computed(() => {
    if (qo.mode === 'pick') return qo.placeholder
    return indexing.value ? 'Indexing files…' : 'Search files by name. Type ? to see all prefixes'
  })
  const quickEmpty = computed(() => {
    if (qo.mode === 'pick') return 'No match.'
    const extra = quickExtras.empty.value
    if (extra) return extra
    if (qo.text.startsWith('@')) {
      if (!current.value) return 'Open a file to see its symbols.'
      if (quickSymsBusy.value) return 'Loading symbols…'
      return quickSyms.value === null ? 'No symbols. Symbols come from the language server for this file type.' : 'No symbol matches.'
    }
    if (qo.text.startsWith('>')) return 'No command matches.'
    return `No files match "${qo.text}". Try fewer letters, or type > for commands.`
  })
  async function loadIndex(): Promise<void> {
    if (indexing.value) return
    indexing.value = true
    try {
      const res = await indexFiles()
      const list: string[] = []
      const abs = new Map<string, string>()
      res.folders.forEach((f, i) => {
        const s = f.includes('\\') ? '\\' : '/'
        const prefix = res.folders.length > 1 ? `${baseName(f)}/` : ''
        for (const rel of res.files[i] ?? []) {
          const shown = prefix + rel
          list.push(shown)
          abs.set(shown, f + s + rel.replace(/\//g, s))
        }
      })
      indexAbs = abs
      index.value = markRaw(list)
      indexStale.value = false
    } catch (e) { toast(errorText(e)) } finally { indexing.value = false }
  }
  function openQuick(prefix = ''): void {
    if (qo.open && qo.mode === 'pick') resolvePick(null)
    Object.assign(qo, { open: true, text: prefix, mode: 'quick', label: 'Quick Open' })
    if (prefix === '@') void loadQuickSymbols()
    else if (!index.value || indexStale.value) void loadIndex()
  }

  function onPick(it: PickItem): void {
    const mode = qo.mode
    qo.open = false
    if (mode === 'pick') resolvePick(it)
    else void it.run?.()
  }
  watch(() => qo.open && qo.mode === 'quick' && qo.text.startsWith('@'), (on, was) => { if (on && !was) void loadQuickSymbols() })
  function closeQuick(): void {
    qo.open = false
    resolvePick(null)
    focused.value.view?.focus()
  }

  return {
    index, indexing, commands, quickItems, quickPlaceholder, quickHint, quickEmpty, openQuick, onPick, closeQuick,
  }
}

export type EditorPalette = ReturnType<typeof useEditorPalette>
