import { computed, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { createEntry, renameEntry, copyEntry, trashEntries, untrashEntries, errorCode, errorText } from './api'
import { baseName, dirName, isInside, joinPath, samePath, splitNewName } from './paths'
import { editorSettings } from './settings'
import type { ExplorerTree, Row } from './useExplorerTree'

export interface ExplorerEvents {
  open: [path: string, preview: boolean]
  moved: [from: string, to: string]
  deleted: [paths: string[]]
  changed: [paths: string[]]
  toast: [text: string, action?: { label: string; keys?: string; run: () => void }]
  addFolder: []
}

type Emit = <K extends keyof ExplorerEvents>(event: K, ...args: ExplorerEvents[K]) => void

export function useExplorerOperations(props: { roots: string[]; dirty: string[] }, tree: ExplorerTree, emit: Emit) {
  const { expand, reloadDir, rows, focusedIndex, focusRow, focusPath, reveal } = tree
  type Op = { kind: 'move'; from: string; to: string } | { kind: 'trash'; paths: string[] } | { kind: 'create'; path: string }
  interface Edit { kind: 'file' | 'folder' | 'rename'; dir: string; path?: string; value: string }
  const edit = ref<Edit | null>(null)
  const editError = ref('')
  const clip = ref<{ mode: 'cut' | 'copy'; path: string } | null>(null)
  const confirmDel = ref<{ path: string; name: string } | null>(null)
  const undoStack: Op[] = []
  // Buat dan rename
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

  // Hapus, pindah, salin, undo
  function askDelete(r: Row | undefined = rows.value[focusedIndex.value]): void {
    if (!r || r.root) return
    confirmDel.value = { path: r.e.path, name: r.e.name }
    // Perubahan yang belum disimpan selalu ditanyakan.
    if (!editorSettings.confirmDelete && !props.dirty.some((p) => isInside(p, r.e.path))) void doDelete()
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
    emit('toast', `Moved ${d.name} to the Recycle Bin`, { label: 'Undo', keys: 'Ctrl Z', run: () => void undoOp(op) })
    focusRow()
  }
  // F5: nama bentrok saat memindah (drag, Ctrl X / Ctrl V)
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

  /** Baris tempat input muncul: setelah folder target (buat baru) atau baris itu sendiri (rename). */
  function editAfter(r: Row): boolean {
    return !!edit.value && edit.value.kind !== 'rename' && r.e.path === edit.value.dir
  }
  const editValue = computed({ get: () => edit.value?.value ?? '', set: (v: string) => { if (edit.value) edit.value.value = v } })
  return {
    edit, editError, clip, confirmDel, targetDir, startNew, startRename, editKey,
    commitEdit, askDelete, doDelete, clash, infoText, clashKeepBoth, clashReplace, moveTo, paste,
    undoOp, editAfter, editValue,
  }
}
