<script setup lang="ts">
// Explorer Kova Editor (MVP 1): pohon folder, buat, rename, pindah (seret
// atau Ctrl X / Ctrl V), salin, hapus ke Recycle Bin, dan undo (Ctrl Z).
// Seret memakai pointer event, bukan drag HTML5: penangan drop file Tauri
// di Windows menelan drag HTML5 di dalam webview.
// KE1 K1: ikon jenis file, huruf status git (M, U, D), file dari .gitignore
// redup, dan file nesting (lockfile di bawah manifest, .env.* di bawah .env).
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, shallowRef } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import ContextMenu, { type MenuItem } from './ContextMenu.vue'
import {
  listDir, createEntry, renameEntry, copyEntry, trashEntries, untrashEntries, errorCode, errorText, type DirEntry,
} from './api'
import { baseName, dirName, isInside, joinPath, relPath, samePath, splitNewName } from './paths'
import { fileIcon } from './fileIcons'
import { nestEntries } from './nesting'
import { GIT_LABEL, gitLookup, gitNote, type GitFolder } from './gitStatus'

const props = defineProps<{ roots: string[]; activePath: string | null; dirtyCount: number; rootLabel?: string }>()
const emit = defineEmits<{
  open: [path: string, preview: boolean]
  moved: [from: string, to: string]
  deleted: [paths: string[]]
  changed: [paths: string[]]
  toast: [text: string, action?: { label: string; run: () => void }]
  addFolder: []
}>()

type Op = { kind: 'move'; from: string; to: string } | { kind: 'trash'; paths: string[] } | { kind: 'create'; path: string }
/** `nested`: file yang dilipat di bawah file ini (file nesting). */
interface Row { e: DirEntry; depth: number; root: boolean; nested: DirEntry[] }
interface Edit { kind: 'file' | 'folder' | 'rename'; dir: string; path?: string; value: string }

const children = reactive(new Map<string, DirEntry[]>())
const expanded = reactive(new Set<string>())
const failed = reactive(new Map<string, string>())
const focusPath = ref<string | null>(null)
const edit = ref<Edit | null>(null)
const editError = ref('')
const clip = ref<{ mode: 'cut' | 'copy'; path: string } | null>(null)
const menu = ref<{ x: number; y: number; items: MenuItem[] } | null>(null)
const confirmDel = ref<{ path: string; name: string } | null>(null)
const undoStack: Op[] = []
const treeEl = ref<HTMLElement | null>(null)

const rows = computed<Row[]>(() => {
  const out: Row[] = []
  const walk = (dir: string, depth: number) => {
    for (const { e, nested } of nestEntries(children.get(dir) ?? [])) {
      out.push({ e, depth, root: false, nested })
      if (e.dir && expanded.has(e.path)) walk(e.path, depth + 1)
      else if (nested.length && expanded.has(e.path)) for (const n of nested) out.push({ e: n, depth: depth + 1, root: false, nested: [] })
    }
  }
  for (const r of props.roots) {
    const name = props.roots.length === 1 && props.rootLabel ? props.rootLabel : baseName(r)
    out.push({ e: { name, path: r, dir: true }, depth: 0, root: true, nested: [] })
    if (expanded.has(r)) walk(r, 1)
  }
  return out
})
const focusedIndex = computed(() => Math.max(0, rows.value.findIndex((r) => r.e.path === focusPath.value)))

async function loadDir(path: string): Promise<void> {
  try {
    children.set(path, await listDir(path))
    failed.delete(path)
  } catch (e) {
    children.delete(path)
    if (props.roots.includes(path)) failed.set(path, errorText(e))
    else {
      // Folder sudah hilang (dihapus dari luar): lupakan isinya.
      for (const p of [...expanded]) if (isInside(p, path)) expanded.delete(p)
    }
  }
}
async function init(): Promise<void> {
  for (const r of props.roots) {
    expanded.add(r)
    await loadDir(r)
  }
  if (!focusPath.value) focusPath.value = props.roots[0] ?? null
  void loadGit()
}
async function expand(path: string): Promise<void> {
  if (!children.has(path)) await loadDir(path)
  expanded.add(path)
}
function toggle(e: DirEntry): void {
  if (expanded.has(e.path)) expanded.delete(e.path)
  else if (e.dir) void expand(e.path)
  else expanded.add(e.path)
}
/** Folder, atau file dengan file nesting di bawahnya. */
const hasKids = (r: Row) => r.e.dir || r.nested.length > 0

// ---------- status git (huruf di kanan nama, file .gitignore redup)
const git = shallowRef<GitFolder[]>([])
const lookup = computed(() => gitLookup(git.value))
let gitTimer = 0
let gitBusy = false
async function loadGit(): Promise<void> {
  if (gitBusy) return
  gitBusy = true
  try {
    git.value = await invoke<GitFolder[]>('editor_git_status')
  } catch {
    git.value = []
  } finally {
    gitBusy = false
  }
}
function scheduleGit(ms = 400): void {
  window.clearTimeout(gitTimer)
  gitTimer = window.setTimeout(() => void loadGit(), ms)
}
const gitNotes = computed(() => git.value
  .map((f) => gitNote(f, props.roots.length === 1 && props.rootLabel ? props.rootLabel : baseName(f.folder)))
  .filter((n): n is string => !!n))
/** Status git file (tanpa folder: git tidak memberi huruf untuk folder yang dilacak). */
function letter(r: Row): string | null {
  if (r.root || r.e.dir) return null
  const st = lookup.value.status(r.e.path)
  return st && st !== 'I' ? st : null
}
function rowLabel(r: Row): string {
  let s = r.e.name
  const st = letter(r)
  if (st) s += `, ${GIT_LABEL[st as keyof typeof GIT_LABEL]}`
  if (!r.root && lookup.value.ignored(r.e.path)) s += ', ignored by git'
  if (r.nested.length) s += `, ${r.nested.length} nested file${r.nested.length === 1 ? '' : 's'}`
  return s
}
const onWinFocus = () => scheduleGit(100)
onMounted(() => window.addEventListener('focus', onWinFocus))
onBeforeUnmount(() => {
  window.removeEventListener('focus', onWinFocus)
  window.clearTimeout(gitTimer)
})

// ---------- refresh dari watcher
const pending = new Set<string>()
let flushTimer = 0
function refresh(paths: string[]): void {
  for (const p of paths) {
    const parent = dirName(p)
    if (children.has(parent)) pending.add(parent)
    if (children.has(p)) pending.add(p)
  }
  window.clearTimeout(flushTimer)
  flushTimer = window.setTimeout(() => {
    const list = [...pending]
    pending.clear()
    for (const d of list) void loadDir(d)
  }, 50)
  scheduleGit()
}
function reloadDir(dir: string): Promise<void> {
  return children.has(dir) || props.roots.includes(dir) ? loadDir(dir) : Promise.resolve()
}

/** Buka folder induk sampai path terlihat, lalu fokuskan barisnya. */
async function reveal(path: string): Promise<void> {
  const root = props.roots.find((r) => isInside(path, r))
  if (!root) return
  const chain: string[] = []
  for (let d = dirName(path); d && isInside(d, root) && !samePath(d, root); d = dirName(d)) chain.unshift(d)
  expanded.add(root)
  for (const d of chain) await expand(d)
  focusPath.value = path
  await nextTick()
  treeEl.value?.querySelector<HTMLElement>(`[data-path="${CSS.escape(path)}"]`)?.scrollIntoView({ block: 'nearest' })
}

function focusRow(): void {
  void nextTick(() => treeEl.value?.querySelector<HTMLElement>(`[data-row="${focusedIndex.value}"]`)?.focus())
}

// ---------- buat dan rename
function targetDir(r: Row | undefined): string {
  if (!r) return props.roots[0]
  return r.e.dir ? r.e.path : dirName(r.e.path)
}
async function startNew(kind: 'file' | 'folder', dir = targetDir(rows.value[focusedIndex.value])): Promise<void> {
  await expand(dir)
  edit.value = { kind, dir, value: '' }
  editError.value = ''
}
function startRename(r: Row | undefined = rows.value[focusedIndex.value]): void {
  if (!r || r.root) return
  edit.value = { kind: 'rename', dir: dirName(r.e.path), path: r.e.path, value: r.e.name }
  editError.value = ''
}
function editKey(e: KeyboardEvent): void {
  e.stopPropagation()
  if (e.key === 'Enter') { e.preventDefault(); void commitEdit() }
  else if (e.key === 'Escape') { e.preventDefault(); cancelEdit() }
}
function cancelEdit(): void {
  edit.value = null
  editError.value = ''
  focusRow()
}
let committing = false
async function commitEdit(): Promise<void> {
  const ed = edit.value
  if (!ed || committing) return
  const value = ed.value.trim()
  if (!value || (ed.kind === 'rename' && value === baseName(ed.path!))) return cancelEdit()
  committing = true
  try {
    if (ed.kind === 'rename') {
      const to = await renameEntry(ed.path!, joinPath(ed.dir, value))
      undoStack.push({ kind: 'move', from: ed.path!, to })
      emit('moved', ed.path!, to)
      edit.value = null
      await reloadDir(ed.dir)
      focusPath.value = to
    } else {
      const parts = splitNewName(value)
      let dir = ed.dir
      let first: string | null = null
      for (let i = 0; i < parts.length; i++) {
        const last = i === parts.length - 1
        const p = joinPath(dir, parts[i])
        try {
          await createEntry(p, !last || ed.kind === 'folder')
          first ??= p
        } catch (e) {
          // Folder perantara yang sudah ada dipakai saja.
          if (last || errorCode(e) !== 'exists') throw e
        }
        dir = p
      }
      if (first) undoStack.push({ kind: 'create', path: first })
      edit.value = null
      await reloadDir(ed.dir)
      if (parts.length > 1) await reveal(dir)
      focusPath.value = dir
      if (ed.kind === 'file') emit('open', dir, false)
    }
    focusRow()
  } catch (e) {
    editError.value = errorText(e)
  } finally {
    committing = false
  }
}

// ---------- hapus, pindah, salin, undo
function askDelete(r: Row | undefined = rows.value[focusedIndex.value]): void {
  if (!r || r.root) return
  confirmDel.value = { path: r.e.path, name: r.e.name }
}
async function doDelete(): Promise<void> {
  const d = confirmDel.value
  confirmDel.value = null
  if (!d) return
  try {
    await trashEntries([d.path])
  } catch (e) {
    emit('toast', `Couldn't delete ${d.name}: ${errorText(e)}`)
    focusRow()
    return
  }
  const op: Op = { kind: 'trash', paths: [d.path] }
  undoStack.push(op)
  emit('deleted', [d.path])
  await reloadDir(dirName(d.path))
  focusPath.value = dirName(d.path)
  emit('toast', `${d.name} moved to the Recycle Bin.`, { label: 'Undo', run: () => void undoOp(op) })
  focusRow()
}
// ---------- F5: nama bentrok saat memindah (drag, Ctrl X / Ctrl V)
interface EntryInfo { dir: boolean; size: number; modified: number }
const clash = ref<{ from: string; dir: string; moving: EntryInfo | null; existing: EntryInfo | null } | null>(null)
function infoText(i: EntryInfo | null): string {
  if (!i) return ''
  const size = i.dir ? 'folder' : i.size >= 1024 * 1024 ? `${(i.size / 1048576).toFixed(1)} MB` : i.size >= 1024 ? `${Math.round(i.size / 1024)} KB` : `${i.size} bytes`
  const days = Math.floor((Date.now() - i.modified) / 86_400_000)
  const when = days <= 0 ? 'edited today' : days === 1 ? 'edited yesterday' : `edited ${days} days ago`
  return `${size} · ${when}`
}
async function showClash(from: string, dir: string): Promise<void> {
  const info = (p: string) => invoke<EntryInfo | null>('editor_entry_info', { path: p }).catch(() => null)
  clash.value = { from, dir, moving: await info(from), existing: await info(joinPath(dir, baseName(from))) }
}
/** Keep both: file yang dipindah diberi nama `web (1).php`. */
async function clashKeepBoth(): Promise<void> {
  const c = clash.value
  clash.value = null
  if (!c) return
  try {
    const to = await invoke<string>('editor_keep_both_path', { dir: c.dir, name: baseName(c.from), isDir: !!c.moving?.dir })
    await moveTo(c.from, c.dir, to)
  } catch (e) {
    emit('toast', `Couldn't move ${baseName(c.from)}: ${errorText(e)}`)
  }
}
/** Replace: yang lama ke Recycle Bin dulu (bisa dikembalikan), lalu pindah. */
async function clashReplace(): Promise<void> {
  const c = clash.value
  clash.value = null
  if (!c) return
  const old = joinPath(c.dir, baseName(c.from))
  try {
    await trashEntries([old])
    emit('deleted', [old])
  } catch (e) {
    emit('toast', `Couldn't replace ${baseName(old)}: ${errorText(e)}`)
    return
  }
  await moveTo(c.from, c.dir)
}

async function moveTo(from: string, dir: string, target?: string): Promise<void> {
  const to = target ?? joinPath(dir, baseName(from))
  if (samePath(dirName(from), dir)) return
  try {
    const got = await renameEntry(from, to)
    undoStack.push({ kind: 'move', from, to: got })
    emit('moved', from, got)
    await reloadDir(dirName(from))
    await expand(dir)
    await reloadDir(dir)
    focusPath.value = got
  } catch (e) {
    if (errorCode(e) === 'exists' && !target) {
      await showClash(from, dir)
      return
    }
    emit('toast', `Couldn't move ${baseName(from)}: ${errorText(e)}`)
  }
}
async function paste(r: Row | undefined = rows.value[focusedIndex.value]): Promise<void> {
  const c = clip.value
  if (!c) return
  const dir = targetDir(r)
  if (c.mode === 'cut') {
    clip.value = null
    await moveTo(c.path, dir)
    return
  }
  try {
    const got = await copyEntry(c.path, dir)
    undoStack.push({ kind: 'create', path: got })
    await expand(dir)
    await reloadDir(dir)
    focusPath.value = got
  } catch (e) {
    emit('toast', `Couldn't paste ${baseName(c.path)}: ${errorText(e)}`)
  }
}
async function undoOp(op?: Op): Promise<void> {
  if (op) {
    const i = undoStack.lastIndexOf(op)
    if (i < 0) return
    undoStack.splice(i, 1)
  } else {
    op = undoStack.pop()
  }
  if (!op) {
    emit('toast', 'Nothing to undo in the Explorer.')
    return
  }
  try {
    if (op.kind === 'move') {
      await renameEntry(op.to, op.from)
      emit('moved', op.to, op.from)
      await reloadDir(dirName(op.to))
      await reloadDir(dirName(op.from))
      focusPath.value = op.from
    } else if (op.kind === 'trash') {
      await untrashEntries(op.paths)
      for (const p of op.paths) await reloadDir(dirName(p))
      emit('changed', op.paths)
      focusPath.value = op.paths[0]
      emit('toast', `${op.paths.map(baseName).join(', ')} restored.`)
    } else {
      await trashEntries([op.path])
      emit('deleted', [op.path])
      await reloadDir(dirName(op.path))
    }
  } catch (e) {
    emit('toast', `Couldn't undo: ${errorText(e)}`)
  }
}

function copyText(text: string): void {
  void navigator.clipboard.writeText(text).then(() => emit('toast', 'Copied.'), () => emit('toast', "Couldn't copy to the clipboard."))
}
function rootOf(p: string): string {
  return props.roots.find((r) => isInside(p, r)) ?? props.roots[0]
}

// ---------- menu konteks
function openMenu(ev: MouseEvent | null, r: Row | undefined): void {
  if (r) focusPath.value = r.e.path
  const el = r ? treeEl.value?.querySelector<HTMLElement>(`[data-path="${CSS.escape(r.e.path)}"]`) : null
  const box = el?.getBoundingClientRect()
  const x = ev ? ev.clientX : (box ? box.left + 24 : 40)
  const y = ev ? ev.clientY : (box ? box.bottom : 80)
  const isRoot = !r || r.root
  menu.value = {
    x, y,
    items: [
      { label: 'New File…', run: () => startNew('file', targetDir(r)) },
      { label: 'New Folder…', run: () => startNew('folder', targetDir(r)) },
      { sep: true, label: '' },
      { label: 'Cut', keys: 'Ctrl X', disabled: isRoot, run: () => { if (r) clip.value = { mode: 'cut', path: r.e.path } } },
      { label: 'Copy', keys: 'Ctrl C', disabled: isRoot, run: () => { if (r) clip.value = { mode: 'copy', path: r.e.path } } },
      { label: 'Paste', keys: 'Ctrl V', disabled: !clip.value, run: () => paste(r) },
      { sep: true, label: '' },
      { label: 'Copy Path', keys: 'Shift Alt C', disabled: !r, run: () => r && copyText(r.e.path) },
      { label: 'Copy Relative Path', disabled: !r, run: () => r && copyText(relPath(r.e.path, rootOf(r.e.path))) },
      { sep: true, label: '' },
      { label: 'Rename…', keys: 'F2', disabled: isRoot, run: () => startRename(r) },
      { label: 'Delete', keys: 'Delete', disabled: isRoot, run: () => askDelete(r) },
    ],
  }
}
function closeMenu(): void {
  menu.value = null
  focusRow()
}

// ---------- keyboard
function treeKey(ev: KeyboardEvent): void {
  if (edit.value) return
  const list = rows.value
  if (!list.length) return
  const i = focusedIndex.value
  const cur = list[i]
  const ctrl = ev.ctrlKey || ev.metaKey
  const k = ev.key.length === 1 ? ev.key.toLowerCase() : ev.key
  let handled = true
  if (k === 'ArrowDown') focusPath.value = list[Math.min(list.length - 1, i + 1)].e.path
  else if (k === 'ArrowUp') focusPath.value = list[Math.max(0, i - 1)].e.path
  else if (k === 'Home') focusPath.value = list[0].e.path
  else if (k === 'End') focusPath.value = list[list.length - 1].e.path
  else if (k === 'ArrowRight' && hasKids(cur)) {
    if (!expanded.has(cur.e.path)) toggle(cur.e)
    else if (list[i + 1]?.depth > cur.depth) focusPath.value = list[i + 1].e.path
  } else if (k === 'ArrowLeft') {
    if (hasKids(cur) && expanded.has(cur.e.path)) expanded.delete(cur.e.path)
    else {
      const parent = list.slice(0, i).reverse().find((r) => r.depth < cur.depth)
      if (parent) focusPath.value = parent.e.path
    }
  } else if (k === 'Enter' && !ctrl) { if (cur.e.dir) toggle(cur.e); else emit('open', cur.e.path, false) }
  else if (k === ' ' && !cur.e.dir) emit('open', cur.e.path, true)
  else if (k === 'F2') startRename(cur)
  else if (k === 'Delete') askDelete(cur)
  else if (ctrl && k === 'x' && !cur.root) clip.value = { mode: 'cut', path: cur.e.path }
  else if (ctrl && k === 'c' && !cur.root) clip.value = { mode: 'copy', path: cur.e.path }
  else if (ctrl && k === 'v') void paste(cur)
  else if (ctrl && k === 'z') void undoOp()
  else if (ev.shiftKey && ev.altKey && k === 'c') copyText(cur.e.path)
  else if (k === 'ContextMenu' || (ev.shiftKey && k === 'F10')) openMenu(null, cur)
  else if (k === 'Escape' && clip.value) clip.value = null
  else handled = false
  if (handled) {
    ev.preventDefault()
    ev.stopPropagation()
    // Dialog, menu, dan input rename memegang fokus sendiri.
    if (!confirmDel.value && !menu.value && !edit.value) focusRow()
  }
}

// ---------- seret untuk memindah
const drag = reactive({ from: '' as string, active: false, x: 0, y: 0, over: '' as string, startX: 0, startY: 0 })
function rowDown(ev: PointerEvent, r: Row): void {
  if (ev.button !== 0 || r.root || edit.value) return
  drag.from = r.e.path
  drag.active = false
  drag.startX = ev.clientX
  drag.startY = ev.clientY
  window.addEventListener('pointermove', dragMove)
  window.addEventListener('pointerup', dragUp, { once: true })
  window.addEventListener('keydown', dragKey, true)
}
function dropDirAt(x: number, y: number): string {
  const el = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-path]')
  if (!el) return ''
  const p = el.dataset.path!
  return el.dataset.dir === '1' ? p : dirName(p)
}
function dragMove(ev: PointerEvent): void {
  if (!drag.active && Math.hypot(ev.clientX - drag.startX, ev.clientY - drag.startY) < 5) return
  drag.active = true
  drag.x = ev.clientX
  drag.y = ev.clientY
  const dir = dropDirAt(ev.clientX, ev.clientY)
  // Tidak boleh ke dirinya sendiri atau ke dalamnya.
  drag.over = dir && !isInside(dir, drag.from) ? dir : ''
}
function endDrag(): void {
  window.removeEventListener('pointermove', dragMove)
  window.removeEventListener('keydown', dragKey, true)
  drag.active = false
  drag.over = ''
  drag.from = ''
}
function dragUp(): void {
  const { active, over, from } = drag
  endDrag()
  if (active && over && from) void moveTo(from, over)
}
function dragKey(e: KeyboardEvent): void {
  if (e.key === 'Escape') {
    e.preventDefault()
    window.removeEventListener('pointerup', dragUp)
    endDrag()
  }
}
function rowClick(r: Row, pin: boolean): void {
  if (drag.active) return
  focusPath.value = r.e.path
  if (r.e.dir) { if (!pin) toggle(r.e) }
  else emit('open', r.e.path, !pin)
}

/** Baris tempat input muncul: setelah folder target (buat baru) atau baris itu sendiri (rename). */
function editAfter(r: Row): boolean {
  return !!edit.value && edit.value.kind !== 'rename' && r.e.path === edit.value.dir
}
// Rename: pilih nama tanpa ekstensi seperti VS Code.
const vSelect = { mounted: (el: HTMLInputElement) => { el.focus(); const dot = el.value.lastIndexOf('.'); el.setSelectionRange(0, dot > 0 ? dot : el.value.length) } }
const vFocus = { mounted: (el: HTMLElement) => el.focus() }
const editValue = computed({ get: () => edit.value?.value ?? '', set: (v: string) => { if (edit.value) edit.value.value = v } })
function refreshAll(): void {
  for (const d of [...children.keys()]) void loadDir(d)
  void loadGit()
}
function collapseAll(): void {
  expanded.clear()
  for (const r of props.roots) expanded.add(r)
}

defineExpose({ init, refresh, reveal, focus: focusRow, newFile: () => startNew('file'), newFolder: () => startNew('folder'), undo: () => undoOp(), loadDir })
</script>

<template>
  <aside class="kx" aria-label="Explorer">
    <div class="kx-sh">
      <span>Explorer</span>
      <span v-if="dirtyCount" class="kx-badge" :aria-label="`${dirtyCount} unsaved`">{{ dirtyCount }}</span>
      <span class="kx-sp"></span>
      <button type="button" class="kx-icon" aria-label="New file" title="New file" @click="startNew('file')">
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><path d="M9 2H4v12h8V5z M9 2v3h3 M8 8v4 M6 10h4"/></svg>
      </button>
      <button type="button" class="kx-icon" aria-label="New folder" title="New folder" @click="startNew('folder')">
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><path d="M2 4h4l1.5 1.5H14V13H2z M8 8v3.5 M6.25 9.75h3.5"/></svg>
      </button>
      <button v-if="roots.length === 1" type="button" class="kx-icon" aria-label="Add folder to workspace…" title="Add folder to workspace…" @click="emit('addFolder')">
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><path d="M1.5 3.5h4l1.5 1.5h5.5v3 M1.5 3.5V12h6 M12 9.5v5 M9.5 12h5"/></svg>
      </button>
      <button type="button" class="kx-icon" aria-label="Refresh" title="Refresh" @click="refreshAll">
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><path d="M13 8a5 5 0 1 1-1.5-3.5 M13 2.5V5h-2.5"/></svg>
      </button>
      <button type="button" class="kx-icon" aria-label="Collapse folders" title="Collapse folders" @click="collapseAll">
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><path d="M3 3h10v10H3z M5.5 8h5"/></svg>
      </button>
    </div>
    <div ref="treeEl" class="kx-tree" role="tree" aria-label="Files" @keydown="treeKey" @contextmenu.prevent.self="openMenu($event, undefined)">
      <template v-for="(r, i) in rows" :key="r.e.path">
        <div
          v-if="!(edit?.kind === 'rename' && edit.path === r.e.path)"
          :data-row="i" :data-path="r.e.path" :data-dir="r.e.dir ? '1' : '0'" role="treeitem"
          class="kx-row" :class="{ sel: activePath === r.e.path, focus: focusPath === r.e.path, root: r.root, cut: clip?.mode === 'cut' && clip.path === r.e.path, drop: drag.over === r.e.path, ign: !r.root && lookup.ignored(r.e.path) }"
          :style="{ paddingLeft: `${(r.root ? 6 : 10) + Math.max(0, r.depth - 1) * 14}px` }"
          :tabindex="i === focusedIndex ? 0 : -1" :aria-level="r.depth + 1" :aria-selected="activePath === r.e.path"
          :aria-expanded="hasKids(r) ? expanded.has(r.e.path) : undefined" :title="r.root ? r.e.path : r.e.name" :aria-label="rowLabel(r)"
          @click="rowClick(r, false)" @dblclick="rowClick(r, true)" @pointerdown="rowDown($event, r)"
          @contextmenu.prevent.stop="openMenu($event, r)" @focus="focusPath = r.e.path"
        >
          <span v-if="r.e.dir" class="kx-caret" aria-hidden="true">{{ expanded.has(r.e.path) ? '▾' : '▸' }}</span>
          <span v-else-if="r.nested.length" class="kx-caret nest" aria-hidden="true" @click.stop="toggle(r.e)" @dblclick.stop>{{ expanded.has(r.e.path) ? '▾' : '▸' }}</span>
          <span v-else class="kx-caret" aria-hidden="true"></span>
          <span v-if="!r.e.dir" class="kx-fi" :style="{ background: fileIcon(r.e.name).color }" aria-hidden="true">{{ fileIcon(r.e.name).label }}</span>
          <span class="kx-name">{{ r.e.name }}</span>
          <span v-if="r.nested.length && !expanded.has(r.e.path)" class="kx-nest" aria-hidden="true">+ {{ r.nested.length === 1 ? r.nested[0].name : `${r.nested.length} files` }}</span>
          <span v-if="letter(r)" class="kx-gs" :class="`g${letter(r)}`" aria-hidden="true">{{ letter(r) }}</span>
        </div>
        <div v-else class="kx-edit" :style="{ paddingLeft: `${10 + Math.max(0, r.depth - 1) * 14 + 16}px` }">
          <input v-model="editValue" v-select class="kx-input" spellcheck="false" aria-label="New name" :aria-invalid="!!editError" @keydown="editKey" @blur="commitEdit" />
          <p v-if="editError" class="kx-ee" role="alert">{{ editError }}</p>
        </div>
        <div v-if="edit && editAfter(r)" class="kx-edit" :style="{ paddingLeft: `${10 + r.depth * 14 + 16}px` }">
          <input
            v-model="editValue" v-select class="kx-input" spellcheck="false" :placeholder="edit.kind === 'file' ? 'File name' : 'Folder name'"
            :aria-label="edit.kind === 'file' ? 'New file name' : 'New folder name'" :aria-invalid="!!editError" @keydown="editKey" @blur="commitEdit"
          />
          <p v-if="editError" class="kx-ee" role="alert">{{ editError }}</p>
        </div>
      </template>
      <p v-for="[p, msg] in failed" :key="p" class="kx-err" role="alert">{{ baseName(p) }}: {{ msg }}</p>
      <p v-for="n in gitNotes" :key="n" class="kx-hint kx-git">{{ n }}</p>
      <p v-if="roots.length && rows.length === 1 && !failed.size && children.get(roots[0])?.length === 0" class="kx-hint">This folder is empty. Use New file to start.</p>
    </div>
    <div v-if="drag.active" class="kx-ghost" :style="{ left: drag.x + 12 + 'px', top: drag.y + 8 + 'px' }" aria-hidden="true">
      {{ baseName(drag.from) }}<template v-if="drag.over"> → {{ baseName(drag.over) }}</template>
    </div>
    <ContextMenu v-if="menu" :items="menu.items" :x="menu.x" :y="menu.y" label="Explorer" @close="closeMenu" />
    <div v-if="confirmDel" class="ke-scrim">
      <div class="ke-modal" role="alertdialog" aria-modal="true" aria-labelledby="kx-del-t" @keydown.esc="confirmDel = null; focusRow()">
        <h2 id="kx-del-t">Delete {{ confirmDel.name }}?</h2>
        <p>It moves to the Recycle Bin. You can undo with Ctrl Z in the Explorer.</p>
        <div class="acts">
          <button type="button" class="ke-btn" @click="confirmDel = null; focusRow()">Cancel</button>
          <button v-focus type="button" class="ke-btn pri" @click="doDelete">Move to Recycle Bin</button>
        </div>
      </div>
    </div>
      <div v-if="clash" class="ke-scrim">
      <div class="ke-modal" role="dialog" aria-modal="true" aria-labelledby="kx-clash-t" @keydown.esc="clash = null">
        <h2 id="kx-clash-t">{{ baseName(clash.dir) }} already has {{ baseName(clash.from) }}</h2>
        <p>Moving {{ baseName(clash.from) }} from {{ relPath(dirName(clash.from), rootOf(clash.from)) || baseName(dirName(clash.from)) }} into {{ relPath(clash.dir, rootOf(clash.dir)) || baseName(clash.dir) }}.</p>
        <ul class="kx-clash">
          <li><span class="kx-clash-k">Moving</span> {{ baseName(clash.from) }} · {{ infoText(clash.moving) }}</li>
          <li><span class="kx-clash-k">Already there</span> {{ baseName(clash.from) }} · {{ infoText(clash.existing) }}</li>
        </ul>
        <p class="ke-hint">Replace moves the file that is already there to the Recycle Bin first, so you can get it back.</p>
        <div class="acts">
          <button type="button" class="ke-btn" @click="clash = null">Cancel</button>
          <button v-focus type="button" class="ke-btn" @click="clashKeepBoth">Keep both</button>
          <button type="button" class="ke-btn pri" @click="clashReplace">Replace</button>
        </div>
      </div>
    </div>
</aside>
</template>

<style scoped>
.kx { grid-row: 1; display: flex; flex-direction: column; min-height: 0; min-width: 0; height: 100%; }
.kx-sh { height: 34px; flex: none; display: flex; align-items: center; gap: 6px; padding: 0 6px 0 14px; font-size: 12px; font-weight: 600; color: var(--muted); }
.kx-sp { flex: 1; }
.kx-badge { min-width: 16px; height: 16px; padding: 0 4px; border-radius: 8px; background: var(--accent); color: var(--bg); font-size: 11px; display: inline-flex; align-items: center; justify-content: center; }
.kx-icon { width: 24px; height: 22px; display: inline-flex; align-items: center; justify-content: center; border: 0; border-radius: 4px; background: none; color: var(--muted); cursor: pointer; }
.kx-icon:hover { background: var(--surface2); color: var(--text); }
.kx-icon:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.kx-tree { flex: 1; min-height: 0; overflow: auto; padding-bottom: 12px; }
.kx-row { display: flex; align-items: center; gap: 4px; height: 22px; padding-right: 8px; color: var(--text); cursor: pointer; white-space: nowrap; user-select: none; }
.kx-row:hover { background: var(--surface2); }
.kx-row.sel { background: rgba(111, 195, 234, .12); }
.kx-row.root { font-weight: 600; font-size: 12px; }
.kx-row.cut .kx-name { opacity: .55; }
.kx-row.drop { background: rgba(111, 195, 234, .2); box-shadow: inset 0 0 0 1px var(--accent); }
.kx-row:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.kx-caret { width: 12px; flex: none; color: var(--muted); font-size: 10px; }
.kx-caret.nest { cursor: pointer; }
.kx-caret.nest:hover { color: var(--text); }
.kx-name { overflow: hidden; text-overflow: ellipsis; }
.kx-fi { width: 18px; height: 14px; flex: none; border-radius: 3px; font: 700 8.5px/14px var(--font-sans); text-align: center; color: #111317; letter-spacing: -.02em; overflow: hidden; }
.kx-nest { color: var(--faint); font-size: 12px; overflow: hidden; text-overflow: ellipsis; }
.kx-gs { margin-left: auto; padding-left: 8px; font: 500 11px var(--font-mono); }
.kx-gs.gM { color: var(--amber); }
.kx-gs.gU, .kx-gs.gA { color: var(--green); }
.kx-gs.gD, .kx-gs.gC { color: var(--red); }
.kx-gs.gR { color: var(--accent); }
.kx-row.ign .kx-name { color: var(--faint); }
.kx-row.ign .kx-fi { opacity: .55; }
.kx-git { border-top: 1px solid var(--border); margin-top: 8px; }
.kx-edit { padding: 1px 8px 1px 0; }
.kx-input { width: 100%; box-sizing: border-box; height: 22px; padding: 0 6px; border: 1px solid var(--accent); border-radius: 3px; background: var(--bg); color: var(--text); font: 13px var(--font-sans); outline: none; }
.kx-input[aria-invalid="true"] { border-color: var(--red); }
.kx-ee { margin: 2px 0 4px; padding: 4px 6px; border-radius: 4px; background: var(--surface2); color: var(--red); font-size: 12px; white-space: normal; }
.kx-err { padding: 8px 14px; color: var(--red); margin: 0; }
.kx-hint { padding: 8px 14px; color: var(--muted); margin: 0; font-size: 12px; }
.kx-ghost { position: fixed; z-index: 80; padding: 3px 8px; border-radius: 4px; background: var(--surface3); border: 1px solid var(--border-strong); font-size: 12px; pointer-events: none; white-space: nowrap; }
.kx-clash { list-style: none; margin: 8px 0; padding: 0; display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
.kx-clash-k { display: inline-block; min-width: 96px; color: var(--muted); }
</style>
