import { markRaw, nextTick, onBeforeUnmount, toRaw, watch } from 'vue'
import { EditorState } from '@codemirror/state'
import { save as saveDialog } from '@tauri-apps/plugin-dialog'
import { type PickItem } from './QuickPick.vue'
import { readFile, writeFile, statFile, errorCode, errorText, ENCODINGS } from './api'
import { langFor } from './languages'
import { lspClosed, lspFor } from './lsp'
import { editorSettings } from './settings'
import { baseName, isInside, movedPath, samePath } from './paths'
import { dropBackup } from './backups'
import { createTaskQueue } from './taskQueue'
import type { Banner, Tab } from './editorTypes'
import type { EditorModel } from './useEditorModel'
import type { EditorViews } from './useEditorViews'
import type { EditorFiles } from './useEditorFiles'
import type { EditorSession } from './useEditorSession'
import type { EditorTools } from './useEditorTools'

const clock = (ms: number): string => new Date(ms).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })
/** Kalimat pertama error menjadi judul kartu, sisanya penjelasan (WS-F10). */
function saveError(name: string, text: string): Banner {
  const i = text.indexOf('. ')
  const head = (i < 0 ? text : text.slice(0, i)).replace(/\.$/, '')
  return { kind: 'error', title: `Couldn't save ${name}: ${head}`, text: `${i < 0 ? '' : `${text.slice(i + 2)} `}Your changes are still here.` }
}

export function useEditorSave(
  model: EditorModel, views: EditorViews, files: EditorFiles, session: EditorSession,
  tools: EditorTools,
) {
  const {
    relOf, explorer, current, allTabs, viewOf, docOf, replaceDoc, indexStale, toast, dirtyCount,
    editTick, pick,
  } = model
  const { extensions } = views
  const { openFile } = files
  const { scheduleBackup } = session
  const { isPhp, projectFormatter, formatting, runProjectFormatter, formatTab } = tools

  // Satu file ditulis bergiliran: save kedua harus memakai mtime dari save pertama.
  const queue = createTaskQueue<Tab>()
  const saving = (t: Tab): boolean => queue.busy(toRaw(t))
  /** Tunggu semua save file ini selesai. */
  const settled = (t: Tab): Promise<void> => queue.idle(toRaw(t))

  /**
   * `quiet`: simpan otomatis; konflik hanya memberi kartu, tidak membuka perbandingan.
   * Hasil `true` berarti isi saat gilirannya sudah tertulis. Yang diketik sesudahnya
   * tetap ditandai belum tersimpan, jadi periksa juga `t.dirty`.
   */
  function save(t: Tab | null = current.value, force = false, quiet = false): Promise<boolean> {
    if (!t) return Promise.resolve(false)
    const waited = saving(t)
    return queue.run(toRaw(t), () => (waited && !force && !t.dirty ? true : saveNow(t, force, quiet)))
  }
  async function saveNow(t: Tab, force: boolean, quiet: boolean): Promise<boolean> {
    // Format on save: PHP memakai formatter project (setelah file ditulis),
    // bahasa lain (dan PHP tanpa formatter project) memakai LSP sebelum ditulis.
    const phpTool = editorSettings.formatOnSave && !t.large && isPhp(t) ? await projectFormatter(t.path) : null
    if (editorSettings.formatOnSave && !t.large && !phpTool && !force) await formatTab(t, true)
    const { path } = t
    const written = docOf(t).doc
    try {
      const mtime = await writeFile(path, written.toString(), t.eol, t.bom, t.encoding, force ? (t.compare?.mtime ?? null) : t.mtime)
      // Dipindah selama ditulis: tab sudah mengikuti file di path baru dan tetap ditandai.
      if (t.path !== path) return true
      t.mtime = mtime
      t.saved = markRaw(written)
      t.preview = false
      t.restored = false
      t.compare = null
      if (t.banner?.kind !== 'large') t.banner = null
      markSaved(t)
      if (phpTool) {
        await runProjectFormatter(t, phpTool, written)
        if (t.dirty) scheduleBackup()
      }
      return true
    } catch (e) {
      const code = errorCode(e)
      t.banner = code === 'conflict'
        ? { kind: 'conflict', title: `${t.name} changed on disk after you started editing`, text: 'Nothing was saved yet.' }
        : saveError(t.name, errorText(e))
      if (code !== 'conflict') t.compare = null
      else if (!quiet) await openCompare(t)
      return false
    }
  }
  /** Bersih hanya bila isi tab masih sama dengan yang ditulis; selain itu cadangannya diperbarui. */
  function markSaved(t: Tab): void {
    t.dirty = !docOf(t).doc.eq(t.saved)
    if (t.dirty) scheduleBackup()
    else void dropBackup(t.path)
  }
  /** WS-F7: baca isi di disk untuk ditampilkan di samping isi tab. File besar hanya memakai kartu. */
  async function openCompare(t: Tab): Promise<void> {
    if (t.large) return
    try {
      const ft = await readFile(t.path, t.encoding)
      t.compare = { text: ft.text, mtime: ft.mtime }
      if (t.banner?.kind === 'conflict') t.banner.text = `Another program wrote it at ${clock(ft.mtime)}. Nothing was saved yet.`
    } catch (e) {
      t.compare = null
      toast(`Couldn't read ${t.name} from disk: ${errorText(e)}`)
    }
  }
  function closeCompare(t: Tab): void {
    t.compare = null
    void nextTick(() => viewOf(t)?.focus())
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

  /**
   * Ganti isi tab dengan versi di disk (bisa di-undo dengan Ctrl Z). Dibatalkan bila
   * isinya berubah selama file dibaca: ketikan itu datang setelah pengguna memilih.
   */
  async function useDisk(t: Tab): Promise<void> {
    const before = docOf(t).doc
    let ft
    try {
      ft = await readFile(t.path, t.encoding)
    } catch (e) {
      t.banner = { kind: 'error', title: `Couldn't read ${t.name} from disk`, text: errorText(e) }
      return
    }
    if (!docOf(t).doc.eq(before)) {
      changedOnDisk(t)
      return
    }
    replaceDoc(t, ft.text)
    t.saved = markRaw(docOf(t).doc)
    t.mtime = ft.mtime
    t.eol = ft.eol
    t.bom = ft.bom
    t.dirty = false
    t.restored = false
    t.banner = null
    t.compare = null
  }

  function changedOnDisk(t: Tab): void {
    t.banner = { kind: 'changed', title: `${t.name} changed on disk`, text: 'You have unsaved changes. Compare the two versions, or keep editing.' }
  }
  /** Satu tab: file berubah, hilang, atau kembali di disk. */
  async function checkTab(t: Tab): Promise<void> {
    if (formatting.has(t.path) || saving(t)) return
    let m: number | null
    try { m = await statFile(t.path) } catch { return }
    // Save dimulai selama stat: mtime barunya berasal dari Kova sendiri.
    if (saving(t)) return
    if (m === null) {
      if (t.banner?.kind !== 'deleted') t.banner = { kind: 'deleted', title: `${t.name} was deleted on disk`, text: 'Your copy is still open. Save to put it back, or close the tab.' }
      t.mtime = null
      t.compare = null
    } else if (t.mtime === null || m !== t.mtime) {
      if (!t.dirty) {
        await useDisk(t)
        if (t.mtime !== null && !t.dirty) toast(`${t.name} reloaded: it changed on disk and had no unsaved edits.`)
      } else {
        changedOnDisk(t)
        if (t.compare && t.compare.mtime !== m) await openCompare(t)
      }
    }
  }
  /** Saat jendela mendapat fokus (cadangan bila watcher terlewat). */
  async function checkDisk(): Promise<void> {
    for (const t of allTabs.value) await checkTab(t)
  }

  // Watcher, rename, hapus dari Explorer

  async function onDiskChange(paths: string[]): Promise<void> {
    explorer.value?.refresh(paths)
    indexStale.value = true
    for (const t of allTabs.value) {
      if (paths.some((p) => isInside(t.path, p))) await checkTab(t)
    }
  }

  /** File atau folder di-rename / dipindah: tab ikut path barunya. */
  async function onMoved(from: string, to: string): Promise<void> {
    indexStale.value = true
    // Bersamaan: semua path harus langsung benar, juga bila satu tab lama dimuat.
    await Promise.all(allTabs.value.map((t) => {
      const np = movedPath(t.path, from, to)
      return np ? retarget(t, np) : undefined
    }))
  }
  /** Perpindahan terakhir tiap tab, dengan path lama yang belum ditutup di language server. */
  const moves = new WeakMap<Tab, string[]>()
  async function retarget(t: Tab, path: string): Promise<void> {
    const old = [...(moves.get(t) ?? []), t.path]
    moves.set(t, old)
    const latest = () => moves.get(t) === old && allTabs.value.includes(t)
    const name = baseName(path)
    const lang = t.large ? null : langFor(name)
    // Langsung, supaya save selama bahasa dimuat tidak membuat lagi file di path lama.
    Object.assign(t, { path, name, rel: relOf(path), lang: lang?.name ?? 'Plain text' })
    // Cadangan lama baru dihapus setelah yang baru tertulis (dropObsolete).
    if (t.dirty) scheduleBackup()
    const langExt = lang ? await lang.load().catch(() => []) : []
    if (!latest()) return
    const st = docOf(t)
    const lsp = t.large ? { ext: [], server: null } : lspFor(path, name)
    const ns = markRaw(EditorState.create({ doc: st.doc, selection: st.selection, extensions: extensions(langExt, t.readonly, lsp.ext) }))
    const v = viewOf(t)
    Object.assign(t, { server: lsp.server, state: ns })
    if (v) v.setState(ns)
    for (const p of old.splice(0)) if (p !== path) lspClosed(p)
    const { mtime } = t
    const now = await statFile(path).catch(() => mtime)
    // Dipindah lagi, atau save selama stat sudah menetapkan mtime yang lebih baru.
    if (latest() && t.mtime === mtime && !saving(t)) t.mtime = now
  }
  async function onDeleted(paths: string[]): Promise<void> {
    indexStale.value = true
    for (const t of allTabs.value) if (paths.some((p) => isInside(t.path, p))) await checkTab(t)
  }

  // Encoding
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
    const before = docOf(t).doc
    try {
      const ft = await readFile(t.path, enc)
      if (!docOf(t).doc.eq(before)) {
        toast(`${t.name} was edited while it was being reopened. Your text is unchanged.`)
        return
      }
      replaceDoc(t, ft.text)
      Object.assign(t, { saved: markRaw(docOf(t).doc), mtime: ft.mtime, eol: ft.eol, bom: ft.bom, encoding: ft.encoding, dirty: false })
    } catch (e) {
      toast(`Couldn't reopen ${t.name}: ${errorText(e)}`)
    }
  }
  async function saveWithEncoding(t: Tab, id: string): Promise<void> {
    await settled(t)
    const prev = { encoding: t.encoding, bom: t.bom }
    t.encoding = id === 'utf-8-bom' ? 'utf-8' : id
    // UTF-16 selalu dengan BOM supaya bisa dikenali lagi saat dibuka.
    t.bom = id === 'utf-8-bom' || id.startsWith('utf-16')
    if (!(await save(t))) Object.assign(t, prev)
  }

  function dirtyCount0(): string {
    return `${editTick.value}:${dirtyCount.value}`
  }

  // Auto save (Settings › Editor).
  let autoTimer = 0
  watch(dirtyCount0, () => {
    if (editorSettings.autoSave !== 'afterDelay') return
    window.clearTimeout(autoTimer)
    autoTimer = window.setTimeout(() => {
      for (const t of allTabs.value) if (t.dirty && t.banner?.kind !== 'conflict' && t.banner?.kind !== 'deleted' && !t.readonly) void save(t, false, true)
    }, 1000)
  })
  function saveOnFocusChange(): void {
    if (editorSettings.autoSave !== 'onFocusChange') return
    for (const t of allTabs.value) if (t.dirty && t.banner?.kind !== 'conflict' && t.banner?.kind !== 'deleted' && !t.readonly) void save(t, false, true)
  }
  onBeforeUnmount(() => window.clearTimeout(autoTimer))

  return {
    save, saving, settled, saveAs, saveAll, openCompare, closeCompare, useDisk, checkDisk, onDiskChange, onMoved, onDeleted, chooseEncoding,
    saveOnFocusChange,
  }
}

export type EditorSave = ReturnType<typeof useEditorSave>
