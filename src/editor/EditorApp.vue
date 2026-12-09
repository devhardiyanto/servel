<script setup lang="ts">
// Kova Editor: satu jendela per folder. Explorer dengan operasi file, tab
// dengan preview, CodeMirror 6, simpan dengan deteksi konflik, watcher,
// encoding, hot exit, Quick Open (Ctrl P), palet (Ctrl Shift P), LSP, terminal.
// Editor dibagi per grup (split): satu file hanya terbuka di satu grup.
import { computed, markRaw, nextTick, onBeforeUnmount, onMounted, reactive, ref, shallowRef, toRef, watch, type Ref } from 'vue'
import { Compartment, EditorState, Prec, type Extension, type Text } from '@codemirror/state'
import {
  EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter, highlightSpecialChars,
  drawSelection, dropCursor, rectangularSelection, crosshairCursor, type ViewUpdate,
} from '@codemirror/view'
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands'
import { bracketMatching, foldGutter, foldKeymap, indentOnInput } from '@codemirror/language'
import { searchKeymap, highlightSelectionMatches, gotoLine, openSearchPanel } from '@codemirror/search'
import { autocompletion, closeBrackets, closeBracketsKeymap, completionKeymap } from '@codemirror/autocomplete'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import TerminalPanel from './TerminalPanel.vue'
import Explorer from './Explorer.vue'
import SearchPanel from './SearchPanel.vue'
import ProblemsPanel from './ProblemsPanel.vue'
import OutputPanel from './OutputPanel.vue'
import EditPreview, { type PreviewFile } from './EditPreview.vue'
import EditorSettingsForm from './EditorSettings.vue'
import TitleBar from './TitleBar.vue'
import OutlineView from './OutlineView.vue'
import Watermark from './Watermark.vue'
import { shellCommands } from './shellCommands'
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import { indentUnit } from '@codemirror/language'
import QuickPick, { type PickItem } from './QuickPick.vue'
import ContextMenu, { type MenuItem } from './ContextMenu.vue'
import KovaView from './KovaView.vue'
import TinkerTab from './TinkerTab.vue'
import { useQuickExtras } from './quickPrefixes'
import { useKova } from './kovaStore'
import { hideTinker, openTinker, tinkerStop, tinkerTab } from './tinker'
import {
  editorRoot, indexFiles, readFile, writeFile, statFile, showMain, showLaravelLog, errorCode, errorText, type OpenOrigin,
  backupPut, backupDrop, backupList, editorInfo, watchFolder, ENCODINGS, encodingLabel, phpFormatter, formatFile,
  editorWorkspace, openWorkspace, kovaGroups, readCodeWorkspace, listTasks, appliedSettings, appliedText, type WsFolder, type AppliedSettings,
} from './api'
import { langFor } from './languages'
import { kovaTheme, kovaHighlight } from './theme'
import { rank } from './fuzzy'
import { chord } from './keys'
import {
  INSTALL, capabilities, documentSymbols, lspClosed, lspFor, lspRequest, pathUri, problems, restartServer, setupLsp,
  status as lspStatus, uriPath, stopIdleServers, checkIdle, type LspDiag, type Server,
} from './lsp'
import { applyWindowOverrides, editorSettings, followSettings, setEditorSetting, type EditorSettings } from './settings'
import AppliedSettingsList from '@/components/AppliedSettingsList.vue'
import { baseName, dirName, isInside, movedPath, relPath, samePath } from './paths'
import { chainAt, flatten, kindName, normalize, type FlatSym, type Sym } from './symbols'
import {
  applyTextEdits, lineEditsToTextEdits, minimalChange, previewLines, toOffsets, workspaceEditFiles, type LineEdit, type TextEdit,
} from './edits'

type Eol = '\n' | '\r\n'
interface Banner { kind: 'conflict' | 'changed' | 'deleted' | 'error' | 'large' | 'restored' | 'line'; text: string }
/** File dibuka dari link kova:// atau frame Laravel log (canvas NC3). */
interface Origin { from: OpenOrigin; note: string }
interface Tab {
  path: string
  name: string
  rel: string
  state: EditorState
  saved: Text
  mtime: number | null
  eol: Eol
  bom: boolean
  encoding: string
  large: boolean
  readonly: boolean
  lang: string
  preview: boolean
  dirty: boolean
  banner: Banner | null
  /** Baris info "Opened from ..." dengan Show in Laravel log. */
  origin?: Origin | null
  server: Server | null
}
interface Group { key: number; tabs: Tab[]; active: number; view: EditorView | null }

const win = getCurrentWindow()
const root = ref('')
/** Semua folder jendela ini (workspace bisa beberapa; `root` = folder utama). */
const roots = ref<string[]>([])
const wsName = ref('')
const multi = computed(() => roots.value.length > 1)
const rootName = computed(() => wsName.value || baseName(root.value) || root.value)
/** Folder workspace yang memuat path. */
function rootOf(p: string): string {
  return roots.value.find((r) => isInside(p, r)) ?? root.value
}
/** Path untuk ditampilkan: relatif ke foldernya, dengan nama folder bila workspace. */
function relOf(p: string): string {
  const r = rootOf(p)
  const rel = relPath(p, r)
  return multi.value ? `${baseName(r)}/${rel}` : rel
}
const sep = computed(() => (root.value.includes('\\') ? '\\' : '/'))
const loadError = ref('')
const explorer = ref<InstanceType<typeof Explorer> | null>(null)

// ---------- grup dan tab
// state dan saved diberi markRaw: Vue tidak membungkus objek CodeMirror.
let groupSeq = 0
const groups = ref([{ key: ++groupSeq, tabs: [], active: -1, view: null }]) as Ref<Group[]>
const fg = ref(0)
const focused = computed<Group>(() => groups.value[fg.value] ?? groups.value[0])
const current = computed<Tab | null>(() => focused.value.tabs[focused.value.active] ?? null)
const allTabs = computed(() => groups.value.flatMap((g) => g.tabs))
const cursor = reactive({ line: 1, col: 1, sel: 0 })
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

function activeOf(g: Group): Tab | null {
  return g.tabs[g.active] ?? null
}
function groupOfView(v: EditorView): Group | undefined {
  return groups.value.find((g) => g.view === v)
}
/** Grup tempat tab ini sedang tampil (aktif), bila ada. */
function shownIn(t: Tab): Group | undefined {
  return groups.value.find((g) => activeOf(g) === t)
}
function locate(path: string): { gi: number; i: number } | null {
  for (let gi = 0; gi < groups.value.length; gi++) {
    const i = groups.value[gi].tabs.findIndex((t) => samePath(t.path, path))
    if (i >= 0) return { gi, i }
  }
  return null
}
function tabByPath(path: string): Tab | null {
  const at = locate(path)
  return at ? groups.value[at.gi].tabs[at.i] : null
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
    if (t.preview) t.preview = false
    scheduleBackup()
    editTick.value++
  }
  if ((u.docChanged || u.selectionSet) && g === focused.value) {
    updateCursor(u.state)
    scheduleBulb()
  }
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
    EditorState.readOnly.of(readonly), lsp,
    EditorView.contentAttributes.of({ 'aria-label': 'Editor' }),
    EditorView.updateListener.of(onUpdate),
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
function viewOf(t: Tab): EditorView | null {
  return shownIn(t)?.view ?? null
}
function docOf(t: Tab): EditorState {
  return viewOf(t)?.state ?? t.state
}
/** Ganti isi tab (bisa di-undo dengan Ctrl Z), aktif atau tidak. */
function replaceDoc(t: Tab, text: string): void {
  const v = viewOf(t)
  const st = v?.state ?? t.state
  const tr = st.update({ changes: { from: 0, to: st.doc.length, insert: text } })
  if (v) v.dispatch(tr)
  else t.state = markRaw(tr.state)
}

// Klik lalu dobel klik memanggil openFile dua kali sebelum file selesai dibaca.
const opening = new Map<string, Promise<void>>()
interface OpenOpts { preview?: boolean; line?: number; col?: number; endCol?: number; group?: number; focus?: boolean; origin?: Origin; external?: boolean }
async function openFile(path: string, opts: OpenOpts = {}): Promise<void> {
  const key = path.toLowerCase()
  const pending = opening.get(key)
  if (pending) {
    await pending
    return openFile(path, opts)
  }
  const p = openFileNow(path, opts)
  opening.set(key, p)
  try { await p } finally { opening.delete(key) }
}

async function newTab(path: string, ft: Awaited<ReturnType<typeof readFile>>, preview: boolean): Promise<Tab> {
  const name = baseName(path)
  const lang = ft.large ? null : langFor(name)
  const langExt = lang ? await lang.load() : []
  // File besar tanpa language server (canvas E7).
  const lsp = ft.large ? { ext: [], server: null } : lspFor(path, name)
  const state = EditorState.create({ doc: ft.text, extensions: extensions(langExt, ft.readonly, lsp.ext) })
  return {
    path, name, rel: relOf(path), state: markRaw(state), saved: markRaw(state.doc), mtime: ft.mtime,
    eol: ft.eol, bom: ft.bom, encoding: ft.encoding, large: ft.large, readonly: ft.readonly, lang: lang?.name ?? 'Plain text',
    preview, dirty: false, server: lsp.server,
    banner: ft.large ? { kind: 'large', text: `${name} is ${Math.round(ft.size / 1024 / 1024)} MB. Opened as plain text without highlighting, so the window stays fast.` } : null,
  }
}

async function openFileNow(path: string, opts: OpenOpts): Promise<void> {
  const preview = opts.preview ?? false
  const focus = opts.focus ?? true
  const found = locate(path)
  if (found) {
    const t = groups.value[found.gi].tabs[found.i]
    if (!preview) t.preview = false
    activate(found.gi, found.i, focus)
    if (opts.line) goLine(opts.line, opts.col, opts.endCol)
    markExternal(t, opts)
    return
  }
  let ft
  try {
    ft = await readFile(path)
  } catch (e) {
    toast(`${baseName(path)}: ${errorText(e)}`)
    return
  }
  const tab = await newTab(path, ft, preview)
  const gi = Math.min(opts.group ?? fg.value, groups.value.length - 1)
  const g = groups.value[gi]
  stash(g)
  // Satu tab preview per grup: file preview baru menggantikannya.
  const pv = preview ? g.tabs.findIndex((t) => t.preview && !t.dirty) : -1
  let at: number
  if (pv >= 0) {
    g.tabs.splice(pv, 1, tab)
    at = pv
  } else {
    at = g.active >= 0 ? g.active + 1 : g.tabs.length
    g.tabs.splice(at, 0, tab)
  }
  g.active = -1
  activate(gi, at, focus)
  if (opts.line) goLine(opts.line, opts.col, opts.endCol)
  markExternal(tab, opts)
}

/**
 * File dibuka dari luar (Logs, link kova://, Laravel log): pasang baris asal
 * (NC3) dan beri tahu bila barisnya sudah tidak ada (NC4), bukan diam-diam
 * pindah ke baris lain.
 */
function markExternal(t: Tab, opts: OpenOpts): void {
  if (!opts.external) return
  t.origin = opts.origin ?? null
  const total = docOf(t).doc.lines
  if (opts.line && opts.line > total && !t.banner) {
    t.banner = { kind: 'line', text: `Line ${opts.line} no longer exists. The file has ${total} line${total === 1 ? '' : 's'} now. Opened at the end instead.` }
  } else if (t.banner?.kind === 'line') {
    t.banner = null
  }
}

/** Teks baris asal: "Opened from a kova:// link · ErrorException: ...". */
function originText(o: Origin): string {
  const from = o.from === 'link' ? 'Opened from a kova:// link' : 'Opened from the Laravel log'
  return o.note ? `${from} · ${o.note}` : from
}
async function showInLaravelLog(t: Tab): Promise<void> {
  try {
    await showLaravelLog(t.path)
  } catch (e) {
    toast(errorText(e))
  }
}
/** Nilai `from` dari Rust (URL atau event) menjadi Origin. */
function originOf(from: string | null | undefined, note: string | null | undefined): Origin | undefined {
  return from === 'link' || from === 'laravel-log' ? { from, note: note ?? '' } : undefined
}

function goLine(n: number, col = 1, endCol?: number): void {
  const v = focused.value.view
  if (!v) return
  const line = v.state.doc.line(Math.max(1, Math.min(n, v.state.doc.lines)))
  const pos = Math.min(line.to, line.from + Math.max(0, col - 1))
  const head = endCol ? Math.min(line.to, line.from + Math.max(0, endCol - 1)) : pos
  v.dispatch({ selection: { anchor: pos, head }, effects: EditorView.scrollIntoView(pos, { y: 'center' }) })
  v.focus()
}

// ---------- edit dari search Replace dan LSP (rename, code action)
/** Terapkan edit ke tab yang terbuka (bisa di-undo, tab jadi belum disimpan). */
function editTab(t: Tab, edits: TextEdit[]): void {
  const v = viewOf(t)
  const st = v?.state ?? t.state
  const changes = toOffsets(st.doc.toString(), edits).reverse()
  const tr = st.update({ changes })
  if (v) v.dispatch(tr)
  else {
    t.state = markRaw(tr.state)
    t.dirty = !tr.state.doc.eq(t.saved)
    t.preview = false
    scheduleBackup()
  }
}
/** Terapkan edit ke file: tab bila terbuka, selain itu langsung ke disk. */
async function editFile(path: string, make: (text: string) => { edits: TextEdit[]; skipped: number }): Promise<{ applied: number; skipped: number }> {
  const t = tabByPath(path)
  if (t) {
    const r = make(docOf(t).doc.toString())
    if (r.edits.length) editTab(t, r.edits)
    return { applied: r.edits.length, skipped: r.skipped }
  }
  const ft = await readFile(path)
  const r = make(ft.text)
  if (r.edits.length) await writeFile(path, applyTextEdits(ft.text, r.edits), ft.eol, ft.bom, ft.encoding, ft.mtime)
  return { applied: r.edits.length, skipped: r.skipped }
}
async function applyReplace(files: { path: string; edits: LineEdit[] }[]): Promise<{ files: number; replaced: number; skipped: number }> {
  let nf = 0
  let nr = 0
  let sk = 0
  for (const f of files) {
    const r = await editFile(f.path, (text) => lineEditsToTextEdits(text, f.edits))
    sk += r.skipped
    if (r.applied) { nf++; nr += r.applied }
  }
  return { files: nf, replaced: nr, skipped: sk }
}

// ---------- simbol (Quick Open @, breadcrumbs)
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

async function save(t: Tab | null = current.value, force = false): Promise<boolean> {
  if (!t) return false
  // Format on save: PHP memakai formatter project (setelah file ditulis),
  // bahasa lain (dan PHP tanpa formatter project) memakai LSP sebelum ditulis.
  const phpTool = editorSettings.formatOnSave && !t.large && isPhp(t) ? await projectFormatter(t.path) : null
  if (editorSettings.formatOnSave && !t.large && !phpTool && !force) await formatTab(t, true)
  const st = docOf(t)
  try {
    t.mtime = await writeFile(t.path, st.doc.toString(), t.eol, t.bom, t.encoding, force ? null : t.mtime)
    t.saved = markRaw(st.doc)
    t.dirty = false
    t.preview = false
    if (t.banner?.kind !== 'large') t.banner = null
    void backupDrop(t.path).catch(() => {})
    if (phpTool) await runProjectFormatter(t, phpTool)
    return true
  } catch (e) {
    const code = errorCode(e)
    t.banner = code === 'conflict'
      ? { kind: 'conflict', text: `${t.name} changed on disk after you started editing. Nothing was saved yet.` }
      : { kind: 'error', text: `Couldn't save ${t.name}: ${errorText(e)}` }
    return false
  }
}
/**
 * F10 Save as…: tulis isi tab ke file lain (mis. file asli read-only atau
 * dikunci program lain). Tab asal tetap terbuka dengan perubahannya; file
 * baru dibuka di tab sendiri. Hanya di dalam folder jendela ini.
 */
async function saveAs(t: Tab): Promise<void> {
  let target: string | null
  try {
    target = await saveDialog({ title: `Save ${t.name} as`, defaultPath: t.path })
  } catch (e) {
    toast(errorText(e))
    return
  }
  if (!target) return
  if (samePath(target, t.path)) {
    await save(t)
    return
  }
  try {
    await writeFile(target, docOf(t).doc.toString(), t.eol, t.bom, t.encoding, null)
  } catch (e) {
    toast(`Couldn't save as ${baseName(target)}: ${errorText(e)}`)
    return
  }
  await openFile(target, { preview: false, focus: true })
  toast(t.dirty ? `Saved a copy as ${baseName(target)}. ${t.name} still has your unsaved changes.` : `Saved a copy as ${baseName(target)}.`)
}
async function saveAll(): Promise<void> {
  for (const t of allTabs.value) if (t.dirty) await save(t)
}

/** Ganti isi tab dengan versi di disk (bisa di-undo dengan Ctrl Z). */
async function useDisk(t: Tab): Promise<void> {
  let ft
  try {
    ft = await readFile(t.path, t.encoding)
  } catch (e) {
    t.banner = { kind: 'error', text: errorText(e) }
    return
  }
  replaceDoc(t, ft.text)
  t.saved = markRaw(docOf(t).doc)
  t.mtime = ft.mtime
  t.eol = ft.eol
  t.bom = ft.bom
  t.dirty = false
  t.banner = null
}

/** Satu tab: file berubah, hilang, atau kembali di disk. */
async function checkTab(t: Tab): Promise<void> {
  if (formatting.has(t.path)) return
  let m: number | null
  try { m = await statFile(t.path) } catch { return }
  if (m === null) {
    if (t.banner?.kind !== 'deleted') t.banner = { kind: 'deleted', text: `${t.name} was deleted on disk. Your copy is still open. Save to put it back.` }
    t.mtime = null
  } else if (t.mtime === null || m !== t.mtime) {
    if (!t.dirty) {
      await useDisk(t)
      if (t.mtime !== null) toast(`${t.name} reloaded: it changed on disk and had no unsaved edits.`)
    } else {
      t.banner = { kind: 'changed', text: `${t.name} changed on disk. Saving will ask which version to keep.` }
    }
  }
}
/** Saat jendela mendapat fokus (cadangan bila watcher terlewat). */
async function checkDisk(): Promise<void> {
  for (const t of allTabs.value) await checkTab(t)
}

// ---------- watcher, rename, hapus dari Explorer
let indexStale = false
async function onDiskChange(paths: string[]): Promise<void> {
  explorer.value?.refresh(paths)
  indexStale = true
  for (const t of allTabs.value) {
    if (paths.some((p) => isInside(t.path, p))) await checkTab(t)
  }
}

/** File atau folder di-rename / dipindah: tab ikut path barunya. */
async function onMoved(from: string, to: string): Promise<void> {
  indexStale = true
  for (const t of allTabs.value) {
    const np = movedPath(t.path, from, to)
    if (np) await retarget(t, np)
  }
}
async function retarget(t: Tab, path: string): Promise<void> {
  const st = docOf(t)
  const name = baseName(path)
  const lang = t.large ? null : langFor(name)
  const langExt = lang ? await lang.load() : []
  const lsp = t.large ? { ext: [], server: null } : lspFor(path, name)
  const ns = markRaw(EditorState.create({ doc: st.doc, selection: st.selection, extensions: extensions(langExt, t.readonly, lsp.ext) }))
  const v = viewOf(t)
  if (t.dirty) void backupDrop(t.path).catch(() => {})
  const old = t.path
  Object.assign(t, { path, name, rel: relOf(path), lang: lang?.name ?? 'Plain text', server: lsp.server, state: ns })
  if (v) v.setState(ns)
  lspClosed(old)
  if (t.dirty) scheduleBackup()
  try { t.mtime = await statFile(path) } catch { /* biarkan */ }
}
async function onDeleted(paths: string[]): Promise<void> {
  indexStale = true
  for (const t of allTabs.value) if (paths.some((p) => isInside(t.path, p))) await checkTab(t)
}

// ---------- tutup tab dan jendela
interface Ask { title: string; body: string; files: string[]; resolve: (r: 'save' | 'discard' | 'cancel') => void }
const asking = ref<Ask | null>(null)
function askSave(title: string, body: string, files: string[]): Promise<'save' | 'discard' | 'cancel'> {
  return new Promise((resolve) => { asking.value = { title, body, files, resolve } })
}
function answer(r: 'save' | 'discard' | 'cancel'): void {
  asking.value?.resolve(r)
  asking.value = null
  if (r === 'cancel') focused.value.view?.focus()
}

async function closeTab(gi = fg.value, i = groups.value[gi]?.active ?? -1): Promise<void> {
  const g = groups.value[gi]
  const t = g?.tabs[i]
  if (!g || !t) return
  if (t.dirty) {
    const r = await askSave(`Save changes to ${t.name}?`, "Don't save discards the changes in this file.", [])
    if (r === 'cancel') return
    if (r === 'save' && !(await save(t))) return
    if (r === 'discard') void backupDrop(t.path).catch(() => {})
  }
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

// ---------- Quick Open, palet, pilihan
const qo = reactive({ open: false, text: '', label: 'Quick Open', placeholder: '', mode: 'quick' as 'quick' | 'pick', items: [] as PickItem[] })
let pickResolve: ((v: PickItem | null) => void) | null = null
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
// KE1 K2: `%`, `k `, `?` dan daftar prefix saat kosong (quickPrefixes.ts).
const quickExtras = useQuickExtras(toRef(qo, 'text'), computed(() => qo.open && qo.mode === 'quick'), {
  openQuick,
  openFile: (path, line, col) => void openFile(path, { line, col }),
  rel: (p) => relOf(p),
  roots: () => roots.value,
  recent: () => allTabs.value.map((x) => ({ label: x.name, detail: x.rel, kind: 'Open', run: () => openFile(x.path) })),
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
  if (!t.trim()) {
    return allTabs.value.map((x) => ({ label: x.name, detail: x.rel, run: () => openFile(x.path) }))
  }
  // `file:12` membuka file di baris 12.
  const m = /^(.*?):(\d+)(?::(\d+))?$/.exec(t.trim())
  const q = m ? m[1] : t
  const line = m ? parseInt(m[2], 10) : undefined
  const col = m?.[3] ? parseInt(m[3], 10) : undefined
  return rank(q, index.value ?? []).map((r) => ({
    label: r.path.split('/').pop() ?? r.path, detail: r.path,
    run: () => openFile(indexAbs.get(r.path) ?? r.path, { line, col }),
  }))
})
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
    indexStale = false
  } catch (e) { toast(errorText(e)) } finally { indexing.value = false }
}
function openQuick(prefix = ''): void {
  if (qo.open && qo.mode === 'pick') resolvePick(null)
  Object.assign(qo, { open: true, text: prefix, mode: 'quick', label: 'Quick Open' })
  if (prefix === '@') void loadQuickSymbols()
  else if (!index.value || indexStale) void loadIndex()
}
function pick(items: PickItem[], placeholder: string, label = 'Select'): Promise<PickItem | null> {
  if (pickResolve) resolvePick(null)
  Object.assign(qo, { open: true, text: '', mode: 'pick', items, placeholder, label })
  return new Promise((r) => { pickResolve = r })
}
function resolvePick(v: PickItem | null): void {
  const r = pickResolve
  pickResolve = null
  r?.(v)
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

// ---------- encoding
async function chooseEncoding(action?: 'reopen' | 'save'): Promise<void> {
  const t = current.value
  if (!t) return
  if (!action) {
    const a = await pick([{ label: 'Reopen with Encoding', id: 'reopen' }, { label: 'Save with Encoding', id: 'save' }], 'Select action', 'Encoding')
    if (!a) return
    action = a.id as 'reopen' | 'save'
  }
  const opts: PickItem[] = []
  for (const e of ENCODINGS) {
    opts.push({ label: e.label, id: e.id, detail: e.id === t.encoding && (e.id !== 'utf-8' || !t.bom) ? 'Current' : e.id })
    if (e.id === 'utf-8' && action === 'save') opts.push({ label: 'UTF-8 with BOM', id: 'utf-8-bom', detail: t.encoding === 'utf-8' && t.bom ? 'Current' : 'utf-8' })
  }
  const enc = await pick(opts, action === 'reopen' ? 'Reopen with encoding' : 'Save with encoding', 'Encoding')
  if (!enc?.id) return
  if (action === 'reopen') await reopenWithEncoding(t, enc.id)
  else await saveWithEncoding(t, enc.id)
}
async function reopenWithEncoding(t: Tab, enc: string): Promise<void> {
  if (t.dirty) {
    toast('Save or revert your changes first. Reopening replaces the text with the file on disk.')
    return
  }
  try {
    const ft = await readFile(t.path, enc)
    replaceDoc(t, ft.text)
    Object.assign(t, { saved: markRaw(docOf(t).doc), mtime: ft.mtime, eol: ft.eol, bom: ft.bom, encoding: ft.encoding, dirty: false })
  } catch (e) {
    toast(`Couldn't reopen ${t.name}: ${errorText(e)}`)
  }
}
async function saveWithEncoding(t: Tab, id: string): Promise<void> {
  const prev = { encoding: t.encoding, bom: t.bom }
  t.encoding = id === 'utf-8-bom' ? 'utf-8' : id
  // UTF-16 selalu dengan BOM supaya bisa dikenali lagi saat dibuka.
  t.bom = id === 'utf-8-bom' || id.startsWith('utf-16')
  if (!(await save(t))) Object.assign(t, prev)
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
function focusTree(): void {
  side.value = 'explorer'
  void nextTick(() => explorer.value?.focus())
}

// ---------- side bar
const side = ref<'explorer' | 'search' | 'outline' | 'kova'>('explorer')
// ---------- Outline (KE1 K1): pohon simbol yang sama dengan breadcrumbs
const outlineView = ref<InstanceType<typeof OutlineView> | null>(null)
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
const searchPanel = ref<InstanceType<typeof SearchPanel> | null>(null)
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

// ---------- split (dua grup)
async function ensureGroups(n: number): Promise<void> {
  while (groups.value.length < n) groups.value.push({ key: ++groupSeq, tabs: [], active: -1, view: null })
  await nextTick()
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

// ---------- pintasan jendela (fase bubble, setelah CodeMirror)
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

// ---------- panel bawah: Problems, Output, Terminal
type PanelTab = 'problems' | 'output' | 'terminal'
const panelOpen = ref(false)
const panelTab = ref<PanelTab>('terminal')
const outputServer = ref<Server | null>(null)
const termPanel = ref<InstanceType<typeof TerminalPanel> | null>(null)
function togglePanel(tab: PanelTab): void {
  if (panelOpen.value && panelTab.value === tab) {
    panelOpen.value = false
    focused.value.view?.focus()
    return
  }
  panelOpen.value = true
  panelTab.value = tab
  if (tab === 'terminal') void nextTick(() => termPanel.value?.reveal())
}
function toggleTerminal(): void {
  togglePanel('terminal')
}
function newTerminal(): void {
  panelOpen.value = true
  panelTab.value = 'terminal'
  void nextTick(() => termPanel.value?.add())
}
function showPanelTab(tab: PanelTab): void {
  panelTab.value = tab
  if (tab === 'terminal') void nextTick(() => termPanel.value?.reveal())
}
function hideTerminal(): void {
  panelOpen.value = false
  focused.value.view?.focus()
}

async function about(): Promise<void> {
  try {
    const i = await editorInfo()
    toast(`Kova Editor · WebView2 ${i.webview} · ${i.os}`)
  } catch (e) {
    toast(errorText(e))
  }
}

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

// ---------- file dari Windows Explorer (S4)
async function dropped(paths: string[]): Promise<void> {
  for (const p of paths) {
    if (!roots.value.some((r) => isInside(p, r))) {
      toast(`${baseName(p)} is outside ${rootName.value}. Kova Editor opens files from ${multi.value ? 'the folders of this workspace' : 'this folder'} only.`)
      continue
    }
    await openFile(p)
  }
}

// ---------- toast (opsional dengan satu tombol, mis. Undo)
interface Toast { text: string; action?: { label: string; run: () => void } }
const toastState = ref<Toast | null>(null)
let toastTimer = 0
function toast(text: string, action?: Toast['action']): void {
  toastState.value = { text, action }
  window.clearTimeout(toastTimer)
  toastTimer = window.setTimeout(() => (toastState.value = null), action ? 10000 : 5000)
}
function toastAction(): void {
  const a = toastState.value?.action
  toastState.value = null
  a?.run()
}

// ---------- menu tab
const menu = ref<{ x: number; y: number; items: MenuItem[] } | null>(null)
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

/** Fokus awal dialog pada tombol default (Save). */
const vFocus = { mounted: (el: HTMLElement) => el.focus() }

const dirtyCount = computed(() => allTabs.value.filter((t) => t.dirty).length)
/** Berubah setiap kali isi tab berubah (untuk auto save setelah jeda). */
const editTick = ref(0)
function dirtyCount0(): string {
  return `${editTick.value}:${dirtyCount.value}`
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
let idleTimer: number | undefined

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
const settingsOpen = ref(false)

// Auto save (Settings › Editor).
let autoTimer = 0
watch(dirtyCount0, () => {
  if (editorSettings.autoSave !== 'afterDelay') return
  window.clearTimeout(autoTimer)
  autoTimer = window.setTimeout(() => {
    for (const t of allTabs.value) if (t.dirty && t.banner?.kind !== 'conflict' && t.banner?.kind !== 'deleted' && !t.readonly) void save(t)
  }, 1000)
})
function saveOnFocusChange(): void {
  if (editorSettings.autoSave !== 'onFocusChange') return
  for (const t of allTabs.value) if (t.dirty && t.banner?.kind !== 'conflict' && t.banner?.kind !== 'deleted' && !t.readonly) void save(t)
}

const lspOf = (t: Tab) => (t.server ? lspStatus[t.server] : undefined)
function lspText(t: Tab): string {
  const s = lspOf(t)
  if (!s || !t.server) return ''
  if (s.state === 'running') return s.label
  if (s.state === 'starting') return 'Starting language server…'
  if (s.state === 'restarting') return `Restarting ${s.label}…`
  if (s.state === 'missing') return `Install ${INSTALL[t.server].name} for ${t.lang}`
  return `${s.label} stopped`
}
function lspMenu(ev: MouseEvent, t: Tab): void {
  const server = t.server
  if (!server) return
  const s = lspStatus[server]
  const box = (ev.currentTarget as HTMLElement).getBoundingClientRect()
  menu.value = {
    x: box.left, y: box.top - 8 - 4 * 30,
    items: [
      { label: s?.state === 'missing' ? 'Retry' : 'Restart', run: () => restartServer(server) },
      { label: 'View log', run: () => { outputServer.value = server; panelOpen.value = true; panelTab.value = 'output' } },
      { label: `Copy install command: ${INSTALL[server].command}`, run: () => void navigator.clipboard.writeText(INSTALL[server].command).then(() => toast('Install command copied. Run it in a terminal, then click Retry.')) },
      { label: 'Show problems', run: () => togglePanel('problems') },
    ],
  }
}
const problemCounts = computed(() => {
  let e = 0
  let w = 0
  for (const f of problems.values()) for (const d of f.diags) { if ((d.severity ?? 1) === 1) e++; else if (d.severity === 2) w++ }
  return { e, w }
})

// ---------- LSP: rename dengan pratinjau, code action, format
function isPhp(t: Tab): boolean {
  return /\.php$/i.test(t.name) && !/\.blade\.php$/i.test(t.name)
}
function projectFormatter(path: string): Promise<string | null> {
  return phpFormatter(path).catch(() => null)
}
const formatting = new Set<string>()
/** Formatter project (Pint, PHP-CS-Fixer, phpcbf) pada file yang baru disimpan. */
async function runProjectFormatter(t: Tab, name: string): Promise<void> {
  formatting.add(t.path)
  try {
    await formatFile(t.path)
    const ft = await readFile(t.path, t.encoding)
    const cur = docOf(t).doc.toString()
    const ch = minimalChange(cur, ft.text)
    if (ch) {
      const v = viewOf(t)
      const st = v?.state ?? t.state
      const tr = st.update({ changes: ch })
      if (v) v.dispatch(tr)
      else t.state = markRaw(tr.state)
    }
    t.saved = markRaw(docOf(t).doc)
    t.mtime = ft.mtime
    t.dirty = false
  } catch (e) {
    toast(`Format on save with ${name}: ${errorText(e)}`)
  } finally {
    window.setTimeout(() => formatting.delete(t.path), 500)
  }
}
function withTimeout<T>(p: Promise<T>, ms: number): Promise<T | null> {
  return Promise.race([p, new Promise<null>((r) => window.setTimeout(() => r(null), ms))])
}
/** Format dokumen lewat LSP (`textDocument/formatting`). */
async function formatTab(t: Tab, onSave: boolean): Promise<void> {
  const caps = capabilities(t.path)
  if (!caps?.documentFormattingProvider) {
    if (!onSave) toast(t.server ? `${lspStatus[t.server]?.label ?? 'The language server'} can't format this file.` : `No formatter for ${t.lang}.`)
    return
  }
  try {
    const edits = await withTimeout(lspRequest<TextEdit[]>(t.path, 'textDocument/formatting', {
      textDocument: { uri: pathUri(t.path) }, options: { tabSize: editorSettings.tabSize, insertSpaces: editorSettings.insertSpaces },
    }), onSave ? 3000 : 10000)
    if (edits?.length) editTab(t, edits)
  } catch (e) {
    if (!onSave) toast(`Format failed: ${errorText((e as { message?: string })?.message ?? e)}`)
  }
}

function lspPos(st: EditorState, pos: number): { line: number; character: number } {
  const l = st.doc.lineAt(pos)
  return { line: l.number - 1, character: pos - l.from }
}
/** Terapkan WorkspaceEdit langsung (code action, server applyEdit). */
async function applyWorkspaceEdit(edit: unknown): Promise<boolean> {
  const { files, skipped } = workspaceEditFiles(edit)
  for (const f of files) await editFile(uriPath(f.uri, sep.value), () => ({ edits: f.edits, skipped: 0 }))
  if (skipped) toast(`${skipped} file operation${skipped === 1 ? '' : 's'} (create, rename, delete) skipped: not supported yet.`)
  return files.length > 0
}

// Input nama (rename).
interface PromptState { title: string; value: string; resolve: (v: string | null) => void }
const prompting = ref<PromptState | null>(null)
function prompt(title: string, value: string): Promise<string | null> {
  return new Promise((resolve) => { prompting.value = { title, value, resolve } })
}
function endPrompt(ok: boolean): void {
  const p = prompting.value
  prompting.value = null
  p?.resolve(ok ? p.value : null)
  focused.value.view?.focus()
}
const vSelect = { mounted: (el: HTMLInputElement) => { el.focus(); el.select() } }

const preview = ref<{ title: string; note?: string; files: (PreviewFile & { edits: TextEdit[] })[] } | null>(null)
async function renameSymbol(): Promise<void> {
  const t = current.value
  const v = focused.value.view
  if (!t || !v) return
  const caps = capabilities(t.path)
  if (!caps?.renameProvider) {
    toast(t.server ? 'Rename needs the language server. It is not running for this file.' : `Rename is not available for ${t.lang}.`)
    return
  }
  const st = v.state
  const head = st.selection.main.head
  const word = st.wordAt(head)
  const position = lspPos(st, head)
  const textDocument = { uri: pathUri(t.path) }
  let placeholder = word ? st.sliceDoc(word.from, word.to) : ''
  const rp = caps.renameProvider as { prepareProvider?: boolean } | boolean
  if (typeof rp === 'object' && rp.prepareProvider) {
    try {
      const prep = await lspRequest<{ placeholder?: string; range?: unknown; start?: unknown; defaultBehavior?: boolean } | null>(t.path, 'textDocument/prepareRename', { textDocument, position })
      if (!prep) { toast("This symbol can't be renamed."); return }
      if (prep.placeholder) placeholder = prep.placeholder
    } catch (e) {
      toast(`Can't rename: ${(e as { message?: string })?.message ?? e}`)
      return
    }
  }
  if (!placeholder) { toast('Put the cursor on a symbol to rename it.'); return }
  const name = await prompt(`Rename ${placeholder}`, placeholder)
  if (!name || name === placeholder) return
  let res: unknown
  try {
    res = await lspRequest(t.path, 'textDocument/rename', { textDocument, position, newName: name })
  } catch (e) {
    toast(`Rename failed: ${(e as { message?: string })?.message ?? e}`)
    return
  }
  const { files, skipped } = workspaceEditFiles(res)
  if (!files.length) { toast('The language server found nothing to rename.'); return }
  const list: (PreviewFile & { edits: TextEdit[] })[] = []
  for (const f of files) {
    const path = uriPath(f.uri, sep.value)
    const tab = tabByPath(path)
    let text = ''
    try { text = tab ? docOf(tab).doc.toString() : (await readFile(path)).text } catch { /* file hilang: tampil tanpa baris */ }
    list.push({ path, rel: relOf(path), count: f.edits.length, lines: previewLines(text, f.edits), edits: f.edits })
  }
  list.sort((a, b) => a.rel.localeCompare(b.rel))
  preview.value = {
    title: `Rename ${placeholder} to ${name}`,
    note: skipped ? `${skipped} file operation${skipped === 1 ? '' : 's'} (create, rename, delete) will be skipped: not supported yet.` : undefined,
    files: list,
  }
}
async function applyPreview(paths: string[]): Promise<void> {
  const p = preview.value
  preview.value = null
  if (!p) return
  let n = 0
  for (const f of p.files) {
    if (!paths.includes(f.path)) continue
    try {
      await editFile(f.path, () => ({ edits: f.edits, skipped: 0 }))
      n++
    } catch (e) {
      toast(`Couldn't change ${f.rel}: ${errorText(e)}`)
    }
  }
  toast(`Renamed in ${n} file${n === 1 ? '' : 's'}. Open files are changed but not saved.`)
  focused.value.view?.focus()
}

interface CodeAction { title: string; kind?: string; isPreferred?: boolean; disabled?: unknown; edit?: unknown; command?: unknown; data?: unknown }
async function codeActionsAt(t: Tab, st: EditorState, auto: boolean): Promise<CodeAction[]> {
  const caps = capabilities(t.path)
  if (!caps?.codeActionProvider) return []
  const sel = st.selection.main
  const range = { start: lspPos(st, sel.from), end: lspPos(st, sel.to) }
  const diags = (problems.get(pathUri(t.path))?.diags ?? []).filter((d: LspDiag) => d.range.start.line <= range.end.line && d.range.end.line >= range.start.line)
  const res = await lspRequest<(CodeAction | { title: string; command: string; arguments?: unknown[] })[] | null>(t.path, 'textDocument/codeAction', {
    textDocument: { uri: pathUri(t.path) }, range, context: { diagnostics: diags, triggerKind: auto ? 2 : 1 },
  })
  return (res ?? []).filter((a) => a && !(a as CodeAction).disabled) as CodeAction[]
}
async function showCodeActions(): Promise<void> {
  const t = current.value
  const v = focused.value.view
  if (!t || !v) return
  if (!capabilities(t.path)?.codeActionProvider) {
    toast(t.server ? 'Quick fixes need the language server. It is not running for this file.' : `No quick fixes for ${t.lang}.`)
    return
  }
  let list: CodeAction[]
  try { list = await codeActionsAt(t, v.state, false) } catch (e) { toast(`Quick fix failed: ${(e as { message?: string })?.message ?? e}`); return }
  if (!list.length) { toast('No quick fixes here.'); return }
  list.sort((a, b) => Number(!!b.isPreferred) - Number(!!a.isPreferred))
  const it = await pick(list.map((a, i) => ({ label: a.title, detail: a.kind ?? '', id: String(i) })), 'Select a code action', 'Code actions')
  if (it?.id) await runCodeAction(t, list[Number(it.id)])
}
async function runCodeAction(t: Tab, a: CodeAction): Promise<void> {
  try {
    // Bentuk lama: Command langsung.
    if (typeof a.command === 'string') {
      const c = a as unknown as { command: string; arguments?: unknown[] }
      await lspRequest(t.path, 'workspace/executeCommand', { command: c.command, arguments: c.arguments })
      return
    }
    let act = a
    const cap = capabilities(t.path)?.codeActionProvider as { resolveProvider?: boolean } | boolean | undefined
    if (!act.edit && typeof cap === 'object' && cap.resolveProvider) act = (await lspRequest<CodeAction>(t.path, 'codeAction/resolve', a)) ?? a
    if (act.edit) await applyWorkspaceEdit(act.edit)
    const cmd = act.command as { command: string; arguments?: unknown[] } | undefined
    if (cmd?.command) await lspRequest(t.path, 'workspace/executeCommand', { command: cmd.command, arguments: cmd.arguments })
  } catch (e) {
    toast(`Code action failed: ${(e as { message?: string })?.message ?? e}`)
  }
}

// Lampu (lightbulb) di baris kursor bila ada code action.
const bulb = ref<{ key: number; top: number } | null>(null)
let bulbTimer = 0
let bulbSeq = 0
function scheduleBulb(): void {
  window.clearTimeout(bulbTimer)
  bulb.value = null
  bulbTimer = window.setTimeout(() => void updateBulb(), 600)
}
async function updateBulb(): Promise<void> {
  const g = focused.value
  const t = activeOf(g)
  const v = g.view
  if (!t || !v || !capabilities(t.path)?.codeActionProvider) return
  const seq = ++bulbSeq
  const st = v.state
  let list: CodeAction[] = []
  try { list = await codeActionsAt(t, st, true) } catch { return }
  if (seq !== bulbSeq || v.state !== st || !list.length) return
  const line = st.doc.lineAt(st.selection.main.head)
  const at = v.coordsAtPos(line.from)
  const box = (v.dom.closest('.ke-group') as HTMLElement | null)?.getBoundingClientRect()
  if (!at || !box) return
  bulb.value = { key: g.key, top: at.top - box.top + (at.bottom - at.top) / 2 - 9 }
}

let unFocus: (() => void) | null = null
let unClose: (() => void) | null = null
let unDrop: (() => void) | null = null
let unSettings: (() => void) | null = null
let unOpenAt: (() => void) | null = null
onMounted(async () => {
  window.addEventListener('keydown', onKey)
  // W4: server tanpa file terbuka dihentikan setelah N menit (Settings › Editor).
  idleTimer = window.setInterval(() => checkIdle(editorSettings.stopIdleMinutes), 60_000)
  try {
    root.value = await editorRoot()
    const ws = await editorWorkspace().catch(() => null)
    roots.value = ws?.folders.length ? ws.folders : [root.value]
    wsName.value = ws && !ws.single ? ws.name : ''
    void refreshKovaMembership()
    void loadApplied()
  } catch (e) {
    loadError.value = errorText(e)
    return
  }
  document.title = multi.value ? `${rootName.value} (Workspace) · Kova Editor` : `${rootName.value} · Kova Editor`
  // F12 ke file lain: buka sebagai tab biasa, lalu kembalikan view-nya.
  setupLsp(root.value, {
    display: async (uri) => {
      await openFile(uriPath(uri, sep.value))
      return focused.value.view
    },
    notify: toast,
    applyEdit: applyWorkspaceEdit,
    isOpen: (p) => !!tabByPath(p),
  })
  unSettings = followSettings()
  await nextTick()
  await explorer.value?.init()
  unFocus = await win.onFocusChanged(({ payload }) => {
    if (payload) void checkDisk()
    else saveOnFocusChange()
  })
  // path:line dari Logs Kova (jendela sudah terbuka).
  unOpenAt = await getCurrentWebviewWindow().listen<{ path: string; line: number | null; origin?: string | null; note?: string | null }>('kova-editor-open', (ev) => {
    const { path, line, origin, note } = ev.payload
    void openFile(path, { line: line ?? undefined, external: true, origin: originOf(origin, note) })
  })
  // Hot exit: menutup jendela tidak bertanya. Isi yang belum disimpan
  // ditulis ke cadangan dulu dan kembali saat folder ini dibuka lagi.
  unClose = await win.onCloseRequested(async () => {
    await writeBackups()
    saveSession()
  })
  unDrop = await getCurrentWebview().onDragDropEvent((ev) => {
    if (ev.payload.type === 'drop') void dropped(ev.payload.paths)
  })
  void watchFolder((paths) => void onDiskChange(paths)).catch((e) => toast(`File watcher is off: ${errorText(e)}. Changes from other programs show when the window gets focus.`))
  await restoreSession()
  await restoreBackups()
  // path:line dari Logs Kova (jendela baru): ?file=…&line=…
  const q = new URLSearchParams(location.search)
  const startFile = q.get('file')
  if (startFile) await openFile(startFile, { line: Number(q.get('line')) || undefined, external: true, origin: originOf(q.get('from'), q.get('note')) })
  if (!current.value) focusTree()
  else focused.value.view?.focus()
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
  window.clearInterval(idleTimer)
  unFocus?.()
  unClose?.()
  unDrop?.()
  unSettings?.()
  unOpenAt?.()
  window.clearTimeout(backupTimer)
  window.clearTimeout(autoTimer)
  for (const g of groups.value) g.view?.destroy()
})
</script>

<template>
  <div class="ke">
    <TitleBar :commands="commands" :root="root" :root-name="rootName" @quick="openQuick" @toast="toast" />
    <nav class="ke-act" aria-label="Side bar">
      <button type="button" class="ke-ab" :aria-pressed="side === 'explorer'" aria-label="Explorer" title="Explorer (Ctrl Shift E)" @click="focusTree">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M14 3H6v18h12V7z M14 3v4h4"/></svg>
      </button>
      <button type="button" class="ke-ab" :aria-pressed="side === 'search'" aria-label="Search" title="Search (Ctrl Shift F)" @click="showSearch()">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6"/><path d="M15 15l5 5"/></svg>
      </button>
      <button type="button" class="ke-ab" :aria-pressed="side === 'outline'" aria-label="Outline" title="Outline" @click="showOutline">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M4 6h3 M10 6h10 M7 12h3 M13 12h7 M7 18h3 M13 18h7"/></svg>
      </button>
      <button type="button" class="ke-ab" :aria-pressed="side === 'kova'" aria-label="Kova" title="Kova: project status, services, Logs" @click="side = 'kova'">
        <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z M12 12l8-4.5 M12 12v9 M12 12L4 7.5"/></svg>
      </button>
    </nav>
    <div class="ke-side">
      <Explorer
        v-show="side === 'explorer'" ref="explorer" :roots="roots" :active-path="current?.path ?? null" :dirty-count="dirtyCount"
        @open="(p, pv) => openFile(p, { preview: pv, focus: !pv })" @moved="onMoved" @deleted="onDeleted" @changed="onDiskChange" @toast="toast"
        @add-folder="addFolderToWorkspace"
      />
      <OutlineView
        v-if="side === 'outline'" ref="outlineView" v-bind="outline" @go="(s) => goSymbol(fg, s)"
        @restart="current?.server && restartServer(current.server)" @copy-install="outlineInstall"
      />
      <SearchPanel v-show="side === 'search'" ref="searchPanel" :root-name="rootName" :rel="relOf" :apply="applyReplace" @open="openHit" @toast="toast" />
      <KovaView v-if="side === 'kova'" :roots="roots" :name="rootName" @tinker="openTinker" @add-to-kova="addToKova" />
    </div>
    <div v-if="loadError" class="ke-scrim">
      <div class="ke-modal" role="alertdialog" aria-modal="true" aria-labelledby="ke-le-t">
        <h2 id="ke-le-t">This editor window has no folder</h2>
        <p>{{ loadError }}. Open the project again from Kova (project detail › Kova Editor).</p>
        <div class="acts">
          <button v-focus type="button" class="ke-btn pri" @click="showMain()">Show Kova</button>
        </div>
      </div>
    </div>

    <main class="ke-main">
      <div v-if="notInKova.length && !kovaHintDismissed" class="ke-banner info" role="status">
        <span class="bt"><b>{{ baseName(notInKova[0]) }} is not a Kova project.</b> Editing, search and the terminal work. Logs, tasks and Environment need a project.</span>
        <button type="button" class="ke-btn pri" @click="addToKova(notInKova[0])">Add to Kova</button>
        <button type="button" class="ke-btn" @click="kovaHintDismissed = true">Dismiss</button>
      </div>
      <div v-show="!tinkerTab.shown" class="ke-groups">
        <section
          v-for="(g, gi) in groups" :key="g.key" class="ke-group" :class="{ focused: gi === fg && groups.length > 1 }"
          :aria-label="groups.length > 1 ? `Editor group ${gi + 1}` : 'Editor'" @focusin="fg = gi"
        >
          <div class="ke-tabs" role="tablist" :aria-label="`Open files${groups.length > 1 ? ` in group ${gi + 1}` : ''}`">
            <div
              v-for="(t, i) in g.tabs" :key="t.path" class="ke-tab" :class="{ on: i === g.active, pv: t.preview }" role="tab"
              :aria-selected="i === g.active" :title="t.rel" :tabindex="i === Math.max(0, g.active) ? 0 : -1" :data-tab="`${g.key}-${i}`"
              :aria-label="`${t.name}${t.dirty ? ', unsaved' : ''}${t.preview ? ', preview' : ''}`"
              @click="activate(gi, i)" @dblclick="t.preview = false" @keydown="tabKey($event, gi, i)"
              @auxclick.prevent="closeTab(gi, i)" @contextmenu.prevent="tabMenu($event, gi, i)"
            >
              <span class="nm" :class="{ del: t.banner?.kind === 'deleted' }">{{ t.name }}</span>
              <span v-if="t.dirty" class="dot" aria-label="unsaved">●</span>
              <button v-else type="button" class="x" :aria-label="`Close ${t.name}`" tabindex="-1" @click.stop="closeTab(gi, i)">×</button>
            </div>
          </div>
          <template v-if="activeOf(g)">
            <nav class="ke-crumb" aria-label="Breadcrumbs">
              <template v-for="(c, k) in crumbDirs(activeOf(g)!)" :key="c.path">
                <span v-if="k" class="cs" aria-hidden="true">›</span>
                <button type="button" class="cb" :title="`Reveal ${c.name} in the Explorer`" @click="revealCrumb(c.path)">{{ c.name }}</button>
              </template>
              <template v-for="s in crumbSymbols(g)" :key="s.name + s.sel.start.line">
                <span class="cs" aria-hidden="true">›</span>
                <button type="button" class="cb sym" :title="`${kindName(s.kind)} ${s.name}`" @click="goSymbol(gi, s)">{{ s.name }}</button>
              </template>
            </nav>
            <div v-if="activeOf(g)!.origin" class="ke-origin" role="status">
              <span class="bt">{{ originText(activeOf(g)!.origin!) }}</span>
              <button type="button" class="ke-btn" @click="showInLaravelLog(activeOf(g)!)">Show in Laravel log</button>
              <button type="button" class="x" aria-label="Hide this note" @click="activeOf(g)!.origin = null">×</button>
            </div>
            <div v-if="activeOf(g)!.banner" class="ke-banner" :class="activeOf(g)!.banner!.kind" role="status">
              <span class="bt">{{ activeOf(g)!.banner!.text }}</span>
              <template v-if="activeOf(g)!.banner!.kind === 'conflict' || activeOf(g)!.banner!.kind === 'changed'">
                <button type="button" class="ke-btn" @click="save(activeOf(g), true)">Overwrite with mine</button>
                <button type="button" class="ke-btn" @click="useDisk(activeOf(g)!)">Use disk version</button>
              </template>
              <button v-else-if="activeOf(g)!.banner!.kind === 'deleted'" type="button" class="ke-btn" @click="save(activeOf(g), true)">Save to restore</button>
              <template v-else-if="activeOf(g)!.banner!.kind === 'error'">
                <button type="button" class="ke-btn" @click="saveAs(activeOf(g)!)">Save as…</button>
                <button type="button" class="ke-btn" @click="save(activeOf(g))">Try again</button>
              </template>
              <button v-else-if="activeOf(g)!.banner!.kind === 'restored' || activeOf(g)!.banner!.kind === 'line'" type="button" class="ke-btn" @click="activeOf(g)!.banner = null">Dismiss</button>
            </div>
          </template>
          <div :ref="(el) => mountHost(g, el)" class="ke-host" :class="{ empty: !activeOf(g) }"></div>
          <button
            v-if="bulb && bulb.key === g.key && gi === fg" type="button" class="ke-bulb" :style="{ top: bulb.top + 'px' }"
            aria-label="Show code actions (Ctrl .)" title="Show code actions (Ctrl .)" @mousedown.prevent @click="showCodeActions"
          ><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><path d="M8 1.5a4.5 4.5 0 0 0-2.6 8.2c.4.3.6.7.6 1.1V12h4v-1.2c0-.4.2-.8.6-1.1A4.5 4.5 0 0 0 8 1.5z M6.2 14h3.6"/></svg></button>
          <Watermark v-if="!activeOf(g)" :commands="commands" :title="multi ? `${rootName} (Workspace, ${roots.length} folders)` : rootName" @quick="openQuick" />
        </section>
      </div>
      <TinkerTab
        v-if="tinkerTab.folder" v-show="tinkerTab.shown" :key="tinkerTab.folder" :folder="tinkerTab.folder" :name="baseName(tinkerTab.folder)"
        :file-count="allTabs.length" @open="(p, l) => openFile(p, { line: l })" @close="closeTinker"
      />
      <section v-show="panelOpen" class="ke-panel" aria-label="Panel">
        <div class="ke-ptabs" role="tablist" aria-label="Panel">
          <button v-for="pt in (['problems', 'output', 'terminal'] as const)" :key="pt" type="button" role="tab" class="ke-pt" :aria-selected="panelTab === pt" @click="showPanelTab(pt)">
            {{ pt === 'problems' ? 'Problems' : pt === 'output' ? 'Output' : 'Terminal' }}<span v-if="pt === 'problems' && problemCounts.e + problemCounts.w" class="ke-pn">{{ problemCounts.e + problemCounts.w }}</span>
          </button>
          <span class="sp"></span>
          <button type="button" class="ke-pclose" aria-label="Hide panel" title="Hide panel" @click="hideTerminal">×</button>
        </div>
        <div class="ke-pbody">
          <ProblemsPanel v-if="panelTab === 'problems'" :rel="relOf" @open="(p, l, c) => openFile(p, { line: l, col: c })" />
          <OutputPanel v-else-if="panelTab === 'output'" v-model="outputServer" />
          <TerminalPanel v-show="panelTab === 'terminal'" ref="termPanel" :folder-name="baseName(root)" :font-size="editorSettings.fontSize" @hide="hideTerminal" @error="toast" />
        </div>
      </section>
    </main>

    <footer class="ke-status" aria-label="Status bar">
      <span :title="roots.join('\n')">{{ rootName }}<template v-if="multi"> (Workspace)</template></span>
      <span v-if="indexing">Indexing files…</span>
      <button type="button" class="sb" :title="`${problemCounts.e} errors, ${problemCounts.w} warnings (Ctrl Shift M)`" :aria-label="`${problemCounts.e} errors, ${problemCounts.w} warnings`" @click="togglePanel('problems')">
        <span class="pi err" aria-hidden="true"></span>{{ problemCounts.e }} <span class="pi warn" aria-hidden="true"></span>{{ problemCounts.w }}
      </button>
      <span class="sp"></span>
      <template v-if="current">
        <button v-if="lspOf(current)" type="button" class="sb lsp" :class="lspOf(current)!.state" :title="lspOf(current)!.text" aria-haspopup="menu" @click="lspMenu($event, current)">
          <span class="ldot" aria-hidden="true"></span>{{ lspText(current) }}
        </button>
        <span v-if="current.readonly">Read-only</span>
        <button type="button" class="sb" title="Go to line (Ctrl G)" @click="openQuick(':')">Ln {{ cursor.line }}, Col {{ cursor.col }}<template v-if="cursor.sel"> ({{ cursor.sel }} selected)</template></button>
        <span>{{ current.eol === '\r\n' ? 'CRLF' : 'LF' }}</span>
        <button type="button" class="sb" title="Select encoding" @click="chooseEncoding()">{{ encodingLabel(current.encoding, current.bom) }}</button>
        <span>{{ current.lang }}</span>
      </template>
    </footer>

    <QuickPick
      v-if="qo.open" v-model="qo.text" :items="quickItems" :placeholder="quickPlaceholder" :label="qo.label"
      :busy="qo.mode === 'quick' && indexing && !index" :empty="quickEmpty" @pick="onPick" @close="closeQuick"
    />

    <div v-if="asking" class="ke-scrim">
      <div class="ke-modal" role="dialog" aria-modal="true" :aria-label="asking.title" @keydown.esc="answer('cancel')">
        <h2>{{ asking.title }}</h2>
        <ul v-if="asking.files.length" class="ke-files"><li v-for="f in asking.files" :key="f">{{ f }}</li></ul>
        <p>{{ asking.body }}</p>
        <div class="acts">
          <button type="button" class="ke-btn" @click="answer('cancel')">Cancel</button>
          <button type="button" class="ke-btn" @click="answer('discard')">Don't save</button>
          <button v-focus type="button" class="ke-btn pri" @click="answer('save')">Save</button>
        </div>
      </div>
    </div>

    <ContextMenu v-if="menu" :items="menu.items" :x="menu.x" :y="menu.y" label="Menu" @close="menu = null" />

    <div v-if="prompting" class="ke-scrim">
      <form class="ke-modal" role="dialog" aria-modal="true" aria-labelledby="ke-pr-t" @submit.prevent="endPrompt(true)" @keydown.esc="endPrompt(false)">
        <h2 id="ke-pr-t">{{ prompting.title }}</h2>
        <input v-model="prompting.value" v-select class="ke-input" spellcheck="false" aria-label="New name" />
        <p class="ke-hint">Enter to preview the changes, Esc to cancel.</p>
        <div class="acts">
          <button type="button" class="ke-btn" @click="endPrompt(false)">Cancel</button>
          <button type="submit" class="ke-btn pri">Preview</button>
        </div>
      </form>
    </div>
    <div v-if="showApplied" class="ke-scrim">
      <div class="ke-modal ke-ws" role="dialog" aria-modal="true" aria-labelledby="ke-ap-t" @keydown.esc="showApplied = false">
        <h2 id="ke-ap-t">What was applied</h2>
        <AppliedSettingsList v-if="applied && (applied.used.length || applied.notUsed.length)" :applied="applied" />
        <p v-else>No .vscode/settings.json or .code-workspace settings for this window. Settings › Editor in Kova applies.</p>
        <div class="acts">
          <button v-if="applied && (applied.used.length || applied.notUsed.length)" type="button" class="ke-btn" @click="copyApplied">Copy list</button>
          <button v-focus type="button" class="ke-btn pri" @click="showApplied = false">Done</button>
        </div>
      </div>
    </div>
    <div v-if="makeWs" class="ke-scrim">
      <div class="ke-modal ke-ws" role="dialog" aria-modal="true" aria-labelledby="ke-mw-t" @keydown.esc="makeWs = null">
        <h2 id="ke-mw-t">Make a workspace</h2>
        <p>{{ baseName(root) }} will open together with the folder you picked.</p>
        <label class="ke-field">Workspace name
          <input v-model="makeWs.name" v-focus type="text" maxlength="60" @keydown.enter.prevent="confirmMakeWorkspace" />
        </label>
        <ul>
          <li><b>{{ baseName(root) }}</b> <span class="ke-hint">{{ root }} · {{ notInKova.includes(root) ? 'Added to Kova' : 'Project' }}</span></li>
          <li><b>{{ baseName(makeWs.folder) }}</b> <span class="ke-hint">{{ makeWs.folder }} · added to Kova if it is not a project yet</span></li>
        </ul>
        <p class="ke-hint">Kova makes a group with both folders. No .code-workspace file is written. To undo, move the project out of the group in Projects.</p>
        <p v-if="makeWs.error" class="ke-hint err" role="alert">{{ makeWs.error }}</p>
        <div class="acts">
          <button type="button" class="ke-btn" @click="makeWs = null">Cancel</button>
          <button type="button" class="ke-btn pri" :disabled="!makeWs.name.trim()" @click="confirmMakeWorkspace">Make workspace</button>
        </div>
      </div>
    </div>
    <div v-if="wsPreview" class="ke-scrim">
      <div class="ke-modal ke-ws" role="dialog" aria-modal="true" aria-labelledby="ke-ws-t" @keydown.esc="wsPreview = null">
        <h2 id="ke-ws-t">{{ wsPreview.title }}</h2>
        <p>Preview: Kova opens the folders below in one window. {{ wsPreview.source === 'Kova project group' ? 'From your Kova project group.' : wsPreview.source }}</p>
        <ul class="ke-wsl">
          <li v-for="f in wsPreview.folders" :key="f.path" :class="{ off: !f.exists || f.unsupported }">
            <b>{{ f.name }}</b><span class="p">{{ f.path }}</span>
            <span v-if="f.unsupported" class="why">Skipped: {{ f.unsupported }}</span>
            <span v-else-if="!f.exists" class="why">Skipped: folder not found</span>
          </li>
        </ul>
        <p v-if="wsPreview.ignored.length" class="ke-hint">Not applied: {{ wsPreview.ignored.join(', ') }}. Kova reads the folder list only.</p>
        <div class="acts">
          <button type="button" class="ke-btn" @click="wsPreview = null">Cancel</button>
          <button v-focus type="button" class="ke-btn pri" :disabled="!usableFolders.length" @click="openPreviewWorkspace">Open {{ usableFolders.length }} folder{{ usableFolders.length === 1 ? '' : 's' }}</button>
        </div>
      </div>
    </div>
    <div v-if="settingsOpen" class="ke-scrim">
      <div class="ke-modal ke-set" role="dialog" aria-modal="true" aria-labelledby="ke-set-t" @keydown.esc="settingsOpen = false">
        <h2 id="ke-set-t">Editor settings</h2>
        <p>Also in Kova › Settings › Editor. Changes apply right away.</p>
        <EditorSettingsForm />
        <div class="acts"><button v-focus type="button" class="ke-btn pri" @click="settingsOpen = false; focused.view?.focus()">Done</button></div>
      </div>
    </div>
    <EditPreview v-if="preview" :title="preview.title" :note="preview.note" :files="preview.files" @apply="applyPreview" @cancel="preview = null; focused.view?.focus()" />

    <div class="ke-toast-wrap" role="status" aria-live="polite">
      <div v-if="toastState" class="ke-toast">
        <span>{{ toastState.text }}</span>
        <button v-if="toastState.action" type="button" class="ke-btn" @click="toastAction">{{ toastState.action.label }}</button>
      </div>
    </div>
  </div>
</template>

<style>
html.kova-editor, html.kova-editor body, html.kova-editor #app { height: 100%; margin: 0; overflow: hidden; background: var(--bg); }
/* Dipakai juga oleh komponen anak (Explorer, panel). */
.kova-editor .ke-btn { height: 26px; padding: 0 10px; border-radius: 6px; border: 1px solid var(--border-strong); background: var(--surface2); color: var(--text); font: 500 12px var(--font-sans); cursor: pointer; white-space: nowrap; }
.kova-editor .ke-btn:hover { background: var(--surface3); }
.kova-editor .ke-btn:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.kova-editor .ke-btn:disabled { opacity: .5; cursor: default; }
.kova-editor .ke-btn.pri { background: var(--accent); border-color: var(--accent); color: var(--bg); }
.kova-editor .ke-scrim { position: fixed; inset: 0; z-index: 50; background: rgba(0, 0, 0, .35); display: flex; justify-content: center; align-items: flex-start; }
.kova-editor .ke-modal { margin-top: 18vh; width: min(440px, calc(100% - 32px)); background: var(--surface); border: 1px solid var(--border-strong); border-radius: 12px; box-shadow: var(--shadow-md); padding: 18px 20px; }
.kova-editor .ke-modal h2 { margin: 0 0 8px; font-size: 16px; }
.kova-editor .ke-modal p { margin: 0; color: var(--muted); }
.kova-editor .ke-modal .acts { display: flex; justify-content: flex-end; gap: 8px; margin-top: 16px; }
</style>

<style scoped>
.ke { height: 100%; display: grid; grid-template-columns: 44px 260px minmax(0, 1fr); grid-template-rows: 34px minmax(0, 1fr) 24px; color: var(--text); font: 400 13px/1.4 var(--font-sans); background: var(--bg); }
.ke-act { grid-row: 2; display: flex; flex-direction: column; align-items: center; gap: 4px; padding-top: 6px; background: var(--surface); border-right: 1px solid var(--border); }
.ke-ab { width: 36px; height: 36px; display: inline-flex; align-items: center; justify-content: center; border: 0; border-radius: 6px; background: none; color: var(--muted); cursor: pointer; }
.ke-ab:hover { color: var(--text); }
.ke-ab[aria-pressed="true"] { color: var(--text); box-shadow: inset 2px 0 0 var(--accent); }
.ke-ab:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ke-side { grid-row: 2; min-width: 0; min-height: 0; background: var(--surface); border-right: 1px solid var(--border); }
.ke-main { grid-row: 2; display: flex; flex-direction: column; min-width: 0; min-height: 0; position: relative; }
.ke-groups { flex: 1; min-height: 0; display: flex; }
.ke-group { flex: 1; min-width: 0; display: flex; flex-direction: column; }
.ke-group + .ke-group { border-left: 1px solid var(--border); }
.ke-group.focused .ke-tabs { box-shadow: inset 0 -1px 0 var(--accent); }
.ke-tabs { height: 34px; flex: none; display: flex; overflow-x: auto; background: var(--surface); border-bottom: 1px solid var(--border); scrollbar-width: thin; }
.ke-tab { display: flex; align-items: center; gap: 8px; padding: 0 8px 0 12px; flex: none; white-space: nowrap; color: var(--muted); border-right: 1px solid var(--border); cursor: pointer; }
.ke-tab.on { background: var(--bg); color: var(--text); box-shadow: inset 0 2px 0 var(--accent); }
.ke-tab:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ke-tab.pv .nm { font-style: italic; }
.ke-tab .nm.del { text-decoration: line-through; color: var(--red); }
.ke-tab .dot { color: var(--amber); font-size: 10px; width: 18px; text-align: center; }
.ke-tab .x { width: 18px; height: 18px; border: 0; border-radius: 4px; background: none; color: var(--faint); cursor: pointer; font-size: 14px; line-height: 1; }
.ke-tab .x:hover, .ke-tab .x:focus-visible { background: var(--surface3); color: var(--text); }
.ke-crumb { height: 24px; flex: none; display: flex; align-items: center; gap: 2px; padding: 0 10px; font-size: 12px; color: var(--muted); white-space: nowrap; overflow: hidden; }
.ke-crumb .cb { height: 20px; padding: 0 4px; border: 0; border-radius: 3px; background: none; color: inherit; font: inherit; cursor: pointer; }
.ke-crumb .cb:hover { color: var(--text); background: var(--surface2); }
.ke-crumb .cb:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ke-crumb .cb.sym { color: var(--text); }
.ke-crumb .cs { color: var(--faint); }
.ke-banner { display: flex; align-items: center; gap: 8px; margin: 6px 12px; padding: 8px 12px; border-radius: 8px; border: 1px solid var(--border-strong); background: var(--surface2); font-size: 13px; }
.ke-banner .bt { flex: 1; }
.ke-field { display: flex; flex-direction: column; gap: 4px; font-size: 13px; margin: 8px 0; }
.ke-field input { padding: 6px 8px; border-radius: 6px; border: 1px solid var(--border-strong); background: var(--surface2); color: inherit; font: inherit; }
.ke-hint.err { color: var(--red, #f19a9a); }
.ke-banner.conflict, .ke-banner.changed { border-color: rgba(240, 198, 116, .45); }
.ke-banner.deleted, .ke-banner.error { border-color: rgba(241, 154, 154, .45); }
.ke-banner.restored, .ke-banner.line { border-color: rgba(111, 195, 234, .45); }
.ke-origin { display: flex; align-items: center; gap: 8px; padding: 4px 12px; border-bottom: 1px solid var(--border); background: var(--surface2); font-size: 12px; color: var(--muted); }
.ke-origin .bt { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ke-origin .x { width: 20px; height: 20px; border: 0; border-radius: 4px; background: none; color: var(--faint); cursor: pointer; font-size: 14px; line-height: 1; }
.ke-origin .x:hover { color: var(--text); background: var(--hover, rgba(255, 255, 255, .06)); }
.ke-origin .x:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ke-host { flex: 1; min-height: 0; }
.ke-host.empty { flex: 0; height: 0; overflow: hidden; }
.ke-panel { height: 280px; flex: none; display: flex; flex-direction: column; border-top: 1px solid var(--border); background: var(--bg); }
.ke-ptabs { height: 30px; flex: none; display: flex; align-items: center; gap: 2px; padding: 0 8px; }
.ke-ptabs .sp { flex: 1; }
.ke-pt { height: 24px; padding: 0 10px; border: 0; border-radius: 4px; background: none; color: var(--muted); font: 600 11px var(--font-sans); text-transform: uppercase; letter-spacing: .04em; cursor: pointer; display: inline-flex; align-items: center; gap: 6px; }
.ke-pt[aria-selected="true"] { color: var(--text); box-shadow: inset 0 -1px 0 var(--accent); }
.ke-pt:focus-visible, .ke-pclose:focus-visible, .ke-bulb:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ke-pn { min-width: 16px; padding: 0 4px; border-radius: 8px; background: var(--surface3); color: var(--text); font-size: 10px; text-align: center; }
.ke-pclose { width: 24px; height: 24px; border: 0; border-radius: 4px; background: none; color: var(--muted); cursor: pointer; font-size: 14px; }
.ke-pclose:hover { background: var(--surface2); color: var(--text); }
.ke-pbody { flex: 1; min-height: 0; }
.ke-pbody > * { height: 100%; }
.ke-group { position: relative; }
.ke-bulb { position: absolute; left: 2px; width: 20px; height: 18px; display: inline-flex; align-items: center; justify-content: center; border: 0; border-radius: 3px; background: var(--surface2); color: var(--amber); cursor: pointer; z-index: 5; }
.ke-input { width: 100%; box-sizing: border-box; height: 30px; padding: 0 10px; border: 1px solid var(--accent); border-radius: 6px; background: var(--bg); color: var(--text); font: 13px var(--font-sans); outline: none; }
.ke-hint { margin-top: 6px !important; font-size: 12px; }
.ke-ws { width: min(620px, calc(100% - 32px)); }
.ke-set { width: min(560px, calc(100% - 32px)); margin-top: 8vh; }
.ke-wsl { list-style: none; margin: 12px 0 0; padding: 0; max-height: 40vh; overflow: auto; border: 1px solid var(--border); border-radius: 6px; }
.ke-wsl li { display: flex; flex-wrap: wrap; gap: 2px 10px; padding: 6px 10px; border-bottom: 1px solid var(--border); }
.ke-wsl li:last-child { border-bottom: 0; }
.ke-wsl li .p { color: var(--muted); font-size: 12px; }
.ke-wsl li .why { width: 100%; color: var(--amber); font-size: 12px; }
.ke-wsl li.off b { color: var(--muted); }
.ke-status .pi { display: inline-block; width: 7px; height: 7px; margin: 0 4px 1px 0; border-radius: 50%; background: var(--red); }
.ke-status .pi.warn { margin-left: 6px; background: var(--amber); border-radius: 1px; transform: rotate(45deg); }
.ke-status { grid-column: 1 / 4; display: flex; align-items: center; gap: 14px; padding: 0 10px; border-top: 1px solid var(--border); background: var(--surface); font-size: 12px; color: var(--muted); white-space: nowrap; overflow: hidden; }
.ke-status .sp { flex: 1; }
.ke-status .sb { height: 20px; padding: 0 4px; border: 0; border-radius: 3px; background: none; color: inherit; font: inherit; cursor: pointer; }
.ke-status .sb:hover { background: var(--surface2); color: var(--text); }
.ke-status .sb:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ke-status .lsp { display: inline-flex; align-items: center; gap: 6px; }
.ke-status .ldot { width: 7px; height: 7px; border-radius: 50%; background: var(--faint); }
.ke-status .lsp.running .ldot { background: var(--green); }
.ke-status .lsp.starting .ldot { background: var(--amber); }
.ke-status .lsp.missing .ldot, .ke-status .lsp.error .ldot, .ke-status .lsp.stopped .ldot { background: var(--red); border-radius: 1px; }
.ke-files { margin: 0 0 10px; padding: 0 0 0 18px; color: var(--text); font-size: 12px; }
.ke-toast-wrap { position: fixed; right: 16px; bottom: 36px; z-index: 60; }
.ke-toast { display: flex; align-items: center; gap: 12px; max-width: 460px; padding: 10px 12px; border-radius: 8px; border: 1px solid var(--border-strong); background: var(--surface2); box-shadow: var(--shadow-md); }
</style>
