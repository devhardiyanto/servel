import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, shallowRef } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listDir, errorText, type DirEntry } from './api'
import { baseName, dirName, isInside, joinPath, relPath, rootFor, samePath } from './paths'
import { nestEntries } from './nesting'
import { GIT_LABEL, gitLookup, gitNote, type GitFolder } from './gitStatus'

/** `nested`: file yang dilipat di bawah file ini (file nesting). */
export interface Row { e: DirEntry; depth: number; root: boolean; nested: DirEntry[] }

/** Folder besar yang tidak dibuka sendiri saat file di dalamnya aktif (mis. lewat F12). */
const NO_AUTO_REVEAL = new Set(['node_modules', 'vendor'])

export function useExplorerTree(props: { roots: string[]; rootLabel?: string }) {
  const children = reactive(new Map<string, DirEntry[]>())
  const expanded = reactive(new Set<string>())
  const failed = reactive(new Map<string, string>())
  const focusPath = ref<string | null>(null)
  const treeEl = ref<HTMLElement | null>(null)

  const rows = computed<Row[]>(() => {
    const out: Row[] = []
    const walk = (dir: string, depth: number) => {
      for (const { e, nested } of nestEntries(children.get(dir) ?? [])) {
        // Folder workspace di dalam folder ini sudah punya barisnya sendiri.
        if (e.dir && props.roots.length > 1 && props.roots.some((r) => samePath(r, e.path))) continue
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

  // Status git (huruf di kanan nama, file .gitignore redup)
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

  // Refresh dari watcher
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

  let revealSeq = 0
  /** Buka folder induk sampai path terlihat, lalu pilih barisnya. `auto`: mengikuti file yang aktif. */
  async function reveal(path: string, auto = false): Promise<void> {
    const root = rootFor(props.roots, path)
    if (!root) return
    const seq = ++revealSeq
    const names = relPath(path, root).split('/').filter(Boolean)
    if (auto && names.slice(0, -1).some((n) => NO_AUTO_REVEAL.has(n))) return
    let dir = root
    await expand(root)
    for (const name of names.slice(0, -1)) {
      const next = await childOf(dir, name)
      if (!next || seq !== revealSeq) return
      await expand(next.path)
      dir = next.path
    }
    const last = names.length ? await childOf(dir, names[names.length - 1]) : null
    if (seq !== revealSeq) return
    if (last) {
      const parent = nestEntries(children.get(dir) ?? []).find((x) => x.nested.some((n) => n.path === last.path))
      if (parent) expanded.add(parent.e.path)
    }
    focusPath.value = last?.path ?? dir
    await nextTick()
    treeEl.value?.querySelector<HTMLElement>(`[data-path="${CSS.escape(focusPath.value)}"]`)?.scrollIntoView({ block: 'nearest' })
  }
  /** Entri di `dir`; folder dibaca ulang sekali bila entrinya baru dibuat. */
  async function childOf(dir: string, name: string): Promise<DirEntry | null> {
    const find = () => children.get(dir)?.find((e) => samePath(e.path, joinPath(dir, name))) ?? null
    const hit = find()
    if (hit) return hit
    await loadDir(dir)
    return find()
  }

  function focusRow(): void {
    void nextTick(() => treeEl.value?.querySelector<HTMLElement>(`[data-row="${focusedIndex.value}"]`)?.focus())
  }

  function refreshAll(): void {
    for (const d of [...children.keys()]) void loadDir(d)
    void loadGit()
  }
  function collapseAll(): void {
    expanded.clear()
    for (const r of props.roots) expanded.add(r)
  }
  return {
    children, expanded, failed, focusPath, treeEl, rows, focusedIndex, loadDir, init, toggle, hasKids,
    lookup, gitNotes, letter, rowLabel, refresh, reveal, focusRow, refreshAll, collapseAll, expand,
    reloadDir,
  }
}

export type ExplorerTree = ReturnType<typeof useExplorerTree>
