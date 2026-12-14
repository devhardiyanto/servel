import { useTemplateRef, computed, nextTick, ref, shallowRef } from 'vue'
import OutlineView from './OutlineView.vue'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { invoke } from '@tauri-apps/api/core'
import { useKova } from './kovaStore'
import { hideTinker, openTinker, tinkerStop, tinkerTab } from './tinker'
import {
  errorText, editorInfo, openWorkspace, kovaGroups, readCodeWorkspace, listTasks, appliedSettings,
  appliedText, type WsFolder, type AppliedSettings,
} from './api'
import { INSTALL, status as lspStatus } from './lsp'
import { applyWindowOverrides, type EditorSettings } from './settings'
import { baseName, samePath } from './paths'
import { flatten, type FlatSym, type Sym } from './symbols'
import type { EditorModel } from './useEditorModel'
import type { EditorViews } from './useEditorViews'
import type { EditorFiles } from './useEditorFiles'

export function useEditorPanels(model: EditorModel, views: EditorViews, files: EditorFiles) {
  const {
    root, roots, rootOf, explorer, fg, focused, current, side, searchPanel, panelOpen,
    panelTab, termPanel, toast, pick,
  } = model
  const { symCache, symTick, scheduleSymbols, loadSymbols, crumbPos } = views
  const { openFile, goLine } = files

  function revealCrumb(path: string): void {
    side.value = 'explorer'
    void explorer.value?.reveal(path)
    focusTree()
  }
  function goSymbol(gi: number, s: Sym): void {
    fg.value = gi
    goLine(s.sel.start.line + 1, s.sel.start.character + 1)
  }
  const quickSyms = shallowRef<FlatSym[] | null>(null)
  const quickSymsBusy = ref(false)
  async function loadQuickSymbols(): Promise<void> {
    const t = current.value
    quickSyms.value = null
    if (!t) return
    quickSymsBusy.value = true
    const tree = await loadSymbols(t)
    quickSymsBusy.value = false
    quickSyms.value = tree ? flatten(tree) : null
  }

  function focusTree(): void {
    side.value = 'explorer'
    void nextTick(() => explorer.value?.focus())
  }

  // ---------- Outline (KE1 K1): pohon simbol yang sama dengan breadcrumbs
  const outlineView = useTemplateRef<InstanceType<typeof OutlineView>>('outlineView')
  function showOutline(): void {
    side.value = 'outline'
    if (current.value) scheduleSymbols(current.value, 0)
    void nextTick(() => outlineView.value?.focus())
  }
  const outline = computed(() => {
    void symTick.value
    const t = current.value
    const s = t?.server ? lspStatus[t.server] : undefined
    return {
      file: t?.name ?? null,
      lang: t?.lang ?? '',
      server: t?.server ? { state: s?.state ?? 'starting', label: s?.label ?? 'Language server', install: INSTALL[t.server].name } : null,
      tree: t ? symCache.get(t.path)?.tree : undefined,
      pos: crumbPos.get(focused.value.key) ?? null,
    }
  })
  function outlineInstall(): void {
    const server = current.value?.server
    if (server) void navigator.clipboard.writeText(INSTALL[server].command).then(() => toast('Install command copied. Run it in a terminal, then restart the language server.'))
  }

  function showSearch(replace = false): void {
    side.value = 'search'
    const v = focused.value.view
    const sel = v ? v.state.sliceDoc(v.state.selection.main.from, v.state.selection.main.to) : ''
    void nextTick(() => searchPanel.value?.focus(sel, replace))
  }
  // KE1 K6: tab Tinker untuk project Laravel jendela ini (folder file aktif bila Laravel).
  function openTinkerHere(): void {
    const here = current.value ? rootOf(current.value.path) : root.value
    const laravel = kovaLaravel()
    openTinker(laravel.includes(here) || !laravel.length ? here : laravel[0])
  }
  function kovaLaravel(): string[] {
    return roots.value.filter((r) => useKova().config.value.projects.some((p) => (p.kind ?? '').toLowerCase() === 'laravel' && samePath(p.path, r)))
  }
  function closeTinker(): void {
    const f = tinkerTab.folder
    tinkerTab.folder = null
    hideTinker()
    if (f) void tinkerStop(f).catch(() => undefined)
    focused.value.view?.focus()
  }
  function openHit(path: string, line: number, col: number, endCol: number): void {
    void openFile(path, { line, col, endCol, preview: true })
  }

  async function about(): Promise<void> {
    try {
      const i = await editorInfo()
      toast(`Kova Editor · WebView2 ${i.webview} · ${i.os}`)
    } catch (e) {
      toast(errorText(e))
    }
  }

  // ---------- workspace dan Kova (MVP 4)
  interface WsPreview { title: string; name: string; source: string; folders: WsFolder[]; ignored: string[] }
  const wsPreview = ref<WsPreview | null>(null)
  const usableFolders = computed(() => wsPreview.value?.folders.filter((f) => f.exists && !f.unsupported) ?? [])
  async function openGroup(): Promise<void> {
    let groups
    try { groups = await kovaGroups() } catch (e) { toast(`Couldn't read Kova projects: ${errorText(e)}`); return }
    if (!groups.length) {
      toast('No project groups in Kova yet. Group projects in Projects first, then open the group here.')
      return
    }
    const it = await pick(groups.map((g) => ({ label: g.name, detail: `${g.folders.length} project${g.folders.length === 1 ? '' : 's'}`, id: g.id })), 'Select a project group', 'Project groups')
    const g = groups.find((x) => x.id === it?.id)
    if (g) wsPreview.value = { title: `Open ${g.name} as a workspace`, name: g.name, source: 'Kova project group', folders: g.folders, ignored: [] }
  }

  // ---------- W1/W10: setting dari .vscode/settings.json dan .code-workspace
  const applied = ref<AppliedSettings | null>(null)
  const showApplied = ref(false)
  async function loadApplied(): Promise<void> {
    try {
      applied.value = await appliedSettings()
      applyWindowOverrides(applied.value.overrides as Partial<EditorSettings>)
    } catch {
      applied.value = null
    }
  }
  async function copyApplied(): Promise<void> {
    if (!applied.value) return
    try {
      await navigator.clipboard.writeText(appliedText(applied.value))
      toast('Copied the settings list.')
    } catch {
      toast("Couldn't copy to the clipboard.")
    }
  }

  // ---------- S3, S4: folder di luar Kova dan Add folder to workspace
  const notInKova = ref<string[]>([])
  const kovaHintDismissed = ref(false)
  const makeWs = ref<{ name: string; folder: string; error: string } | null>(null)
  async function refreshKovaMembership(): Promise<void> {
    try {
      notInKova.value = await invoke<string[]>('editor_not_in_kova')
    } catch {
      notInKova.value = []
    }
  }
  async function addToKova(path: string): Promise<void> {
    try {
      await invoke('editor_add_to_kova', { path })
    } catch (e) {
      toast(`Couldn't open Add project: ${errorText(e)}`)
    }
  }
  async function addFolderToWorkspace(): Promise<void> {
    let folder: string | null
    try {
      const r = await openDialog({ title: 'Add folder to workspace', multiple: false, directory: true })
      folder = typeof r === 'string' ? r : null
    } catch (e) {
      toast(errorText(e))
      return
    }
    if (!folder) return
    if (roots.value.some((x) => x.toLowerCase().replace(/[\\/]+$/, '') === folder!.toLowerCase().replace(/[\\/]+$/, ''))) {
      toast(`${baseName(folder)} is already in this window.`)
      return
    }
    makeWs.value = { name: baseName(root.value).split(/[-_.]/)[0] || baseName(root.value), folder, error: '' }
  }
  async function confirmMakeWorkspace(): Promise<void> {
    const m = makeWs.value
    if (!m) return
    try {
      await invoke('editor_make_workspace', { name: m.name, folders: [root.value, m.folder] })
      makeWs.value = null
      toast(`Making the ${m.name} workspace in Kova…`)
    } catch (e) {
      m.error = errorText(e)
    }
  }

  async function importCodeWorkspace(): Promise<void> {
    let file: string | null
    try {
      const r = await openDialog({ title: 'Import .code-workspace', multiple: false, directory: false, filters: [{ name: 'VS Code workspace', extensions: ['code-workspace'] }] })
      file = typeof r === 'string' ? r : null
    } catch (e) {
      toast(errorText(e))
      return
    }
    if (!file) return
    try {
      const cw = await readCodeWorkspace(file)
      wsPreview.value = { title: `Import ${cw.name}.code-workspace`, name: cw.name, source: file, folders: cw.folders, ignored: cw.ignored }
    } catch (e) {
      // W3: error JSONC membawa baris dan kolom; tawarkan membuka file di baris itu.
      const raw = errorText(e)
      const m = /^jsonc:(\d+):\d+:([^\n]*)/.exec(raw)
      if (m) toast(m[2], { label: 'Open at the line', run: () => void openFile(file!, { line: Number(m[1]), preview: false, focus: true }) })
      else toast(`Couldn't import: ${raw}`)
    }
  }
  async function openPreviewWorkspace(): Promise<void> {
    const w = wsPreview.value
    wsPreview.value = null
    if (!w) return
    try {
      await openWorkspace(w.name, usableFolders.value.map((f) => f.path), w.source === 'Kova project group' ? null : w.source)
    } catch (e) {
      toast(`Couldn't open the workspace: ${errorText(e)}`)
    }
  }
  async function runTask(): Promise<void> {
    let tasks
    try { tasks = await listTasks() } catch (e) { toast(`Couldn't read tasks: ${errorText(e)}`); return }
    if (!tasks.length) {
      toast('No tasks found. Tasks come from package.json and composer.json scripts and from the Kova project command.')
      return
    }
    const it = await pick(tasks.map((t, i) => ({ label: t.label, detail: t.detail, kind: t.source, id: String(i) })), 'Select a task to run', 'Tasks')
    const t = it?.id !== undefined ? tasks[Number(it.id)] : null
    if (!t) return
    panelOpen.value = true
    panelTab.value = 'terminal'
    await nextTick()
    void termPanel.value?.add({ title: t.label, cwd: t.cwd, command: t.command })
  }

  return {
    revealCrumb, goSymbol, quickSyms, quickSymsBusy, loadQuickSymbols, focusTree,
    showOutline, outline, outlineInstall, showSearch, openTinkerHere, closeTinker, openHit, about,
    wsPreview, usableFolders, openGroup, applied, showApplied, loadApplied, copyApplied, notInKova,
    kovaHintDismissed, makeWs, refreshKovaMembership, addToKova, addFolderToWorkspace,
    confirmMakeWorkspace, importCodeWorkspace, openPreviewWorkspace, runTask,
  }
}

export type EditorPanels = ReturnType<typeof useEditorPanels>
