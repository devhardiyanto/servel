<script setup lang="ts">
// Kova Editor: satu jendela per folder. Explorer dengan operasi file, tab
// dengan preview, CodeMirror 6, simpan dengan deteksi konflik, watcher,
// encoding, hot exit, Quick Open (Ctrl P), palet (Ctrl Shift P), LSP, terminal.
// Editor dibagi per grup (split): satu file hanya terbuka di satu grup.
import { computed, markRaw, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch, type Ref } from 'vue'
import { Compartment, EditorState, type Extension, type Text } from '@codemirror/state'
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
import QuickPick, { type PickItem } from './QuickPick.vue'
import ContextMenu, { type MenuItem } from './ContextMenu.vue'
import {
  editorRoot, indexFiles, readFile, writeFile, statFile, showMain, errorCode, errorText,
  backupPut, backupDrop, backupList, editorInfo, watchFolder, ENCODINGS, encodingLabel,
} from './api'
import { langFor } from './languages'
import { kovaTheme, kovaHighlight } from './theme'
import { rank } from './fuzzy'
import { chord } from './keys'
import { lspFor, setupLsp, status as lspStatus, uriPath, type Server } from './lsp'
import { baseName, isInside, movedPath, relPath, samePath } from './paths'

type Eol = '\n' | '\r\n'
interface Banner { kind: 'conflict' | 'changed' | 'deleted' | 'error' | 'large' | 'restored'; text: string }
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
  server: Server | null
}
interface Group { key: number; tabs: Tab[]; active: number; view: EditorView | null }

const win = getCurrentWindow()
const root = ref('')
const rootName = computed(() => baseName(root.value) || root.value)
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
const wrap = ref(false)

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
  }
  if ((u.docChanged || u.selectionSet) && g === focused.value) updateCursor(u.state)
}

function extensions(lang: Extension, readonly: boolean, lsp: Extension = []): Extension[] {
  return [
    lineNumbers(), highlightActiveLineGutter(), highlightSpecialChars(), history(), foldGutter(), drawSelection(),
    dropCursor(), EditorState.allowMultipleSelections.of(true), indentOnInput(), bracketMatching(), closeBrackets(),
    autocompletion(), rectangularSelection(), crosshairCursor(), highlightActiveLine(), highlightSelectionMatches(),
    keymap.of([
      // Pintasan VS Code yang berbeda dari default CodeMirror.
      { key: 'Mod-g', run: gotoLine },
      { key: 'Mod-h', run: openSearchPanel },
      ...closeBracketsKeymap, ...defaultKeymap, ...searchKeymap, ...historyKeymap, ...foldKeymap, ...completionKeymap,
      indentWithTab,
    ]),
    kovaTheme, kovaHighlight, lang, wrapComp.of(wrap.value ? EditorView.lineWrapping : []),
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
  fg.value = gi
  const t = g.tabs[i]
  if (i !== g.active || g.view?.state !== t?.state) {
    stash(g)
    g.active = i
    if (t && g.view) {
      g.view.setState(t.state)
      g.view.dispatch({ effects: wrapComp.reconfigure(wrap.value ? EditorView.lineWrapping : []) })
    }
  }
  if (t) updateCursor(g.view?.state ?? t.state)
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
interface OpenOpts { preview?: boolean; line?: number; col?: number; group?: number; focus?: boolean }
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
    path, name, rel: relPath(path, root.value), state: markRaw(state), saved: markRaw(state.doc), mtime: ft.mtime,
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
    if (opts.line) goLine(opts.line, opts.col)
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
  if (opts.line) goLine(opts.line, opts.col)
}

function goLine(n: number, col = 1): void {
  const v = focused.value.view
  if (!v) return
  const line = v.state.doc.line(Math.max(1, Math.min(n, v.state.doc.lines)))
  const pos = Math.min(line.to, line.from + Math.max(0, col - 1))
  v.dispatch({ selection: { anchor: pos }, effects: EditorView.scrollIntoView(pos, { y: 'center' }) })
  v.focus()
}

async function save(t: Tab | null = current.value, force = false): Promise<boolean> {
  if (!t) return false
  const st = docOf(t)
  try {
    t.mtime = await writeFile(t.path, st.doc.toString(), t.eol, t.bom, t.encoding, force ? null : t.mtime)
    t.saved = markRaw(st.doc)
    t.dirty = false
    t.preview = false
    if (t.banner?.kind !== 'large') t.banner = null
    void backupDrop(t.path).catch(() => {})
    return true
  } catch (e) {
    const code = errorCode(e)
    t.banner = code === 'conflict'
      ? { kind: 'conflict', text: `${t.name} changed on disk after you started editing. Nothing was saved yet.` }
      : { kind: 'error', text: `Couldn't save ${t.name}: ${errorText(e)}` }
    return false
  }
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
  Object.assign(t, { path, name, rel: relPath(path, root.value), lang: lang?.name ?? 'Plain text', server: lsp.server, state: ns })
  if (v) v.setState(ns)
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
const index = ref<string[] | null>(null)
const indexing = ref(false)
interface Cmd { label: string; keys?: string; run: () => void | Promise<void> }
const commands: Cmd[] = [
  { label: 'File: Save', keys: 'Ctrl S', run: () => void save() },
  { label: 'File: Save All', keys: 'Ctrl K S', run: saveAll },
  { label: 'File: New File…', run: () => explorer.value?.newFile() },
  { label: 'File: New Folder…', run: () => explorer.value?.newFolder() },
  { label: 'File: Reopen with Encoding', run: () => chooseEncoding('reopen') },
  { label: 'File: Save with Encoding', run: () => chooseEncoding('save') },
  { label: 'File: Revert File', run: () => { if (current.value) void useDisk(current.value) } },
  { label: 'File: Reveal Active File in Explorer', run: () => { if (current.value) void explorer.value?.reveal(current.value.path) } },
  { label: 'View: Close Editor', keys: 'Ctrl W', run: () => closeTab() },
  { label: 'Go to Line…', keys: 'Ctrl G', run: () => openQuick(':') },
  { label: 'View: Toggle Word Wrap', keys: 'Alt Z', run: toggleWrap },
  { label: 'Kova: Show main window', run: () => void showMain() },
  { label: 'Explorer: Focus', keys: 'Ctrl Shift E', run: focusTree },
  { label: 'Explorer: Undo File Operation', run: () => explorer.value?.undo() },
  { label: 'View: Toggle Terminal', keys: 'Ctrl `', run: toggleTerminal },
  { label: 'Terminal: New Terminal', keys: 'Ctrl Shift `', run: newTerminal },
  { label: 'Kova: About Kova Editor', run: about },
]
const quickItems = computed<PickItem[]>(() => {
  const t = qo.text
  if (qo.mode === 'pick') {
    const q = t.trim().toLowerCase()
    return q ? qo.items.filter((it) => (it.label + ' ' + (it.detail ?? '')).toLowerCase().includes(q)) : qo.items
  }
  if (t.startsWith('>')) {
    const q = t.slice(1).trim().toLowerCase()
    return commands.filter((c) => c.label.toLowerCase().includes(q))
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
    run: () => openFile(root.value + sep.value + r.path.replace(/\//g, sep.value), { line, col }),
  }))
})
const quickPlaceholder = computed(() => {
  if (qo.mode === 'pick') return qo.placeholder
  return indexing.value ? 'Indexing files…' : 'Search files by name. > for commands, : for a line'
})
const quickEmpty = computed(() => {
  if (qo.mode === 'pick') return 'No match.'
  if (qo.text.startsWith('>')) return 'No command matches.'
  return `No files match "${qo.text}". Try fewer letters, or type > for commands.`
})
async function loadIndex(): Promise<void> {
  if (indexing.value) return
  indexing.value = true
  try { index.value = markRaw(await indexFiles()); indexStale = false } catch (e) { toast(errorText(e)) } finally { indexing.value = false }
}
function openQuick(prefix = ''): void {
  if (qo.open && qo.mode === 'pick') resolvePick(null)
  Object.assign(qo, { open: true, text: prefix, mode: 'quick', label: 'Quick Open' })
  if (!index.value || indexStale) void loadIndex()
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
  wrap.value = !wrap.value
  for (const g of groups.value) g.view?.dispatch({ effects: wrapComp.reconfigure(wrap.value ? EditorView.lineWrapping : []) })
}
function focusTree(): void {
  explorer.value?.focus()
}

// ---------- pintasan jendela (fase bubble, setelah CodeMirror)
let chordK = 0
function onKey(e: KeyboardEvent): void {
  if (e.defaultPrevented) return
  const c = chord(e)
  if (chordK && Date.now() - chordK < 1500) {
    chordK = 0
    if (c === 'S' || c === 'Ctrl+S') { e.preventDefault(); void saveAll(); return }
  }
  const g = focused.value
  const map: Record<string, () => void> = {
    'Ctrl+S': () => void save(),
    'Ctrl+P': () => openQuick(),
    'Ctrl+Shift+P': () => openQuick('>'),
    'F1': () => openQuick('>'),
    'Ctrl+W': () => void closeTab(),
    'Ctrl+F4': () => void closeTab(),
    'Alt+Z': toggleWrap,
    'Ctrl+Shift+E': focusTree,
    'Ctrl+Tab': () => g.tabs.length && activate(fg.value, (g.active + 1) % g.tabs.length),
    'Ctrl+Shift+Tab': () => g.tabs.length && activate(fg.value, (g.active - 1 + g.tabs.length) % g.tabs.length),
    'Ctrl+K': () => { chordK = Date.now() },
    'Ctrl+`': toggleTerminal,
    'Ctrl+Shift+`': newTerminal,
  }
  const fn = map[c]
  if (fn) {
    e.preventDefault()
    fn()
  }
}

// ---------- terminal
const panelOpen = ref(false)
const termPanel = ref<InstanceType<typeof TerminalPanel> | null>(null)
function toggleTerminal(): void {
  if (panelOpen.value) {
    panelOpen.value = false
    focused.value.view?.focus()
    return
  }
  panelOpen.value = true
  void nextTick(() => termPanel.value?.reveal())
}
function newTerminal(): void {
  panelOpen.value = true
  void nextTick(() => termPanel.value?.add())
}
function hideTerminal(): void {
  panelOpen.value = false
  focused.value.view?.focus()
}

async function about(): Promise<void> {
  try {
    const i = await editorInfo()
    toast(`Kova Editor (Experimental) · WebView2 ${i.webview} · ${i.os}`)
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
const sessionKey = () => `kova.editor.session:${root.value.toLowerCase()}`
function saveSession(): void {
  const s: Session = { groups: groups.value.map((g) => ({ tabs: g.tabs.filter((t) => !t.preview || t.dirty).map((t) => t.path), active: g.active })), focused: fg.value }
  try { localStorage.setItem(sessionKey(), JSON.stringify(s)) } catch { /* tanpa storage */ }
}
async function restoreSession(): Promise<void> {
  let s: Session | null = null
  try { s = JSON.parse(localStorage.getItem(sessionKey()) ?? 'null') } catch { s = null }
  if (!s?.groups?.length) return
  const first = s.groups[0]
  for (const p of first.tabs) await openFile(p, { focus: false, group: 0 })
  const t = first.tabs[first.active]
  const at = t ? locate(t) : null
  if (at) activate(at.gi, at.i, false)
}
let sessionTimer = 0
watch(() => [allTabs.value.map((t) => t.path + (t.preview ? '?' : '')).join('|'), fg.value], () => {
  window.clearTimeout(sessionTimer)
  sessionTimer = window.setTimeout(saveSession, 500)
})

// ---------- file dari Windows Explorer (S4)
async function dropped(paths: string[]): Promise<void> {
  for (const p of paths) {
    if (!isInside(p, root.value)) {
      toast(`${baseName(p)} is outside ${rootName.value}. Kova Editor opens files from this folder only.`)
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
const lspOf = (t: Tab) => (t.server ? lspStatus[t.server] : undefined)
function lspText(t: Tab): string {
  const s = lspOf(t)
  if (!s) return ''
  if (s.state === 'running') return s.text
  if (s.state === 'starting') return 'Starting language server…'
  if (s.state === 'missing') return 'Language server not installed'
  return 'Language server stopped'
}

let unFocus: (() => void) | null = null
let unClose: (() => void) | null = null
let unDrop: (() => void) | null = null
onMounted(async () => {
  window.addEventListener('keydown', onKey)
  try {
    root.value = await editorRoot()
  } catch (e) {
    loadError.value = errorText(e)
    return
  }
  document.title = `${rootName.value} · Kova Editor`
  // F12 ke file lain: buka sebagai tab biasa, lalu kembalikan view-nya.
  setupLsp(root.value, {
    display: async (uri) => {
      await openFile(uriPath(uri, sep.value))
      return focused.value.view
    },
    notify: toast,
  })
  await nextTick()
  await explorer.value?.init()
  unFocus = await win.onFocusChanged(({ payload }) => { if (payload) void checkDisk() })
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
  if (!current.value) focusTree()
  else focused.value.view?.focus()
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
  unFocus?.()
  unClose?.()
  unDrop?.()
  window.clearTimeout(backupTimer)
  for (const g of groups.value) g.view?.destroy()
})
</script>

<template>
  <div class="ke">
    <Explorer
      ref="explorer" class="ke-side" :roots="root ? [root] : []" :active-path="current?.path ?? null" :dirty-count="dirtyCount"
      @open="(p, pv) => openFile(p, { preview: pv, focus: !pv })" @moved="onMoved" @deleted="onDeleted" @changed="onDiskChange" @toast="toast"
    />
    <p v-if="loadError" class="ke-err" role="alert">{{ loadError }}</p>

    <main class="ke-main">
      <div class="ke-groups">
        <section
          v-for="(g, gi) in groups" :key="g.key" class="ke-group" :class="{ focused: gi === fg && groups.length > 1 }"
          :aria-label="groups.length > 1 ? `Editor group ${gi + 1}` : 'Editor'" @focusin="fg = gi"
        >
          <div class="ke-tabs" role="tablist" :aria-label="`Open files${groups.length > 1 ? ` in group ${gi + 1}` : ''}`">
            <div
              v-for="(t, i) in g.tabs" :key="t.path" class="ke-tab" :class="{ on: i === g.active, pv: t.preview }" role="tab"
              :aria-selected="i === g.active" :title="t.rel" tabindex="0"
              @click="activate(gi, i)" @dblclick="t.preview = false" @keydown.enter="activate(gi, i)" @keydown.delete="closeTab(gi, i)"
              @auxclick.prevent="closeTab(gi, i)" @contextmenu.prevent="tabMenu($event, gi, i)"
            >
              <span class="nm" :class="{ del: t.banner?.kind === 'deleted' }">{{ t.name }}</span>
              <span v-if="t.dirty" class="dot" aria-label="unsaved">●</span>
              <button v-else type="button" class="x" :aria-label="`Close ${t.name}`" tabindex="-1" @click.stop="closeTab(gi, i)">×</button>
            </div>
          </div>
          <template v-if="activeOf(g)">
            <div class="ke-crumb">{{ activeOf(g)!.rel.split('/').join(' › ') }}</div>
            <div v-if="activeOf(g)!.banner" class="ke-banner" :class="activeOf(g)!.banner!.kind" role="status">
              <span class="bt">{{ activeOf(g)!.banner!.text }}</span>
              <template v-if="activeOf(g)!.banner!.kind === 'conflict' || activeOf(g)!.banner!.kind === 'changed'">
                <button type="button" class="ke-btn" @click="save(activeOf(g), true)">Overwrite with mine</button>
                <button type="button" class="ke-btn" @click="useDisk(activeOf(g)!)">Use disk version</button>
              </template>
              <button v-else-if="activeOf(g)!.banner!.kind === 'deleted'" type="button" class="ke-btn" @click="save(activeOf(g), true)">Save to restore</button>
              <button v-else-if="activeOf(g)!.banner!.kind === 'error'" type="button" class="ke-btn" @click="save(activeOf(g))">Try again</button>
              <button v-else-if="activeOf(g)!.banner!.kind === 'restored'" type="button" class="ke-btn" @click="activeOf(g)!.banner = null">Dismiss</button>
            </div>
          </template>
          <div :ref="(el) => mountHost(g, el)" class="ke-host" :class="{ empty: !activeOf(g) }"></div>
          <div v-if="!activeOf(g)" class="ke-empty">
            <p><b>{{ rootName }}</b></p>
            <p>Ctrl P opens a file · Ctrl Shift P runs a command · Ctrl ` opens a terminal</p>
          </div>
        </section>
      </div>
      <div v-show="panelOpen" class="ke-panel">
        <TerminalPanel ref="termPanel" :folder-name="rootName" @hide="hideTerminal" @error="toast" />
      </div>
    </main>

    <footer class="ke-status">
      <span>{{ rootName }}</span>
      <span v-if="indexing">Indexing files…</span>
      <span class="sp"></span>
      <template v-if="current">
        <span v-if="lspOf(current)" class="lsp" :class="lspOf(current)!.state" :title="lspOf(current)!.text">
          <span class="ldot" aria-hidden="true"></span>{{ lspText(current) }}
        </span>
        <span v-if="current.readonly">Read-only</span>
        <button type="button" class="sb" title="Go to line (Ctrl G)" @click="openQuick(':')">Ln {{ cursor.line }}, Col {{ cursor.col }}<template v-if="cursor.sel"> ({{ cursor.sel }} selected)</template></button>
        <span>{{ current.eol === '\r\n' ? 'CRLF' : 'LF' }}</span>
        <button type="button" class="sb" title="Select encoding" @click="chooseEncoding()">{{ encodingLabel(current.encoding, current.bom) }}</button>
        <span>{{ current.lang }}</span>
      </template>
      <span class="spike">Experimental</span>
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

    <ContextMenu v-if="menu" :items="menu.items" :x="menu.x" :y="menu.y" label="Tab" @close="menu = null" />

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
.ke { height: 100%; display: grid; grid-template-columns: 260px minmax(0, 1fr); grid-template-rows: minmax(0, 1fr) 24px; color: var(--text); font: 400 13px/1.4 var(--font-sans); background: var(--bg); }
.ke-side { grid-row: 1; background: var(--surface); border-right: 1px solid var(--border); }
.ke-err { position: fixed; left: 270px; top: 40px; color: var(--red); }
.ke-main { grid-row: 1; display: flex; flex-direction: column; min-width: 0; min-height: 0; position: relative; }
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
.ke-crumb { height: 24px; flex: none; display: flex; align-items: center; padding: 0 14px; font-size: 12px; color: var(--muted); white-space: nowrap; overflow: hidden; }
.ke-banner { display: flex; align-items: center; gap: 8px; margin: 6px 12px; padding: 8px 12px; border-radius: 8px; border: 1px solid var(--border-strong); background: var(--surface2); font-size: 13px; }
.ke-banner .bt { flex: 1; }
.ke-banner.conflict, .ke-banner.changed { border-color: rgba(240, 198, 116, .45); }
.ke-banner.deleted, .ke-banner.error { border-color: rgba(241, 154, 154, .45); }
.ke-banner.restored { border-color: rgba(111, 195, 234, .45); }
.ke-host { flex: 1; min-height: 0; }
.ke-host.empty { flex: 0; height: 0; overflow: hidden; }
.ke-panel { height: 280px; flex: none; }
.ke-empty { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; color: var(--muted); text-align: center; padding: 0 16px; }
.ke-empty p { margin: 4px 0; }
.ke-status { grid-column: 1 / 3; display: flex; align-items: center; gap: 14px; padding: 0 10px; border-top: 1px solid var(--border); background: var(--surface); font-size: 12px; color: var(--muted); white-space: nowrap; overflow: hidden; }
.ke-status .sp { flex: 1; }
.ke-status .spike { color: var(--amber); }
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
