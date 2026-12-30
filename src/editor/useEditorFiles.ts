import { markRaw } from 'vue'
import { EditorState } from '@codemirror/state'
import { EditorView } from '@codemirror/view'
import { readFile, writeFile, showLaravelLog, errorText } from './api'
import { langFor } from './languages'
import { lspFor } from './lsp'
import { baseName, isInside } from './paths'
import { editorSettings } from './settings'
import { applyTextEdits, lineEditsToTextEdits, toOffsets, type LineEdit, type TextEdit } from './edits'
import type { Origin, Tab } from './editorTypes'
import type { EditorModel } from './useEditorModel'
import type { EditorViews } from './useEditorViews'

interface Callbacks {
  scheduleBackup: () => void
}

export function useEditorFiles(model: EditorModel, views: EditorViews, callbacks: Callbacks) {
  const {
    roots, multi, rootName, relOf, groups, fg, focused, locate, tabByPath, viewOf, docOf, toast,
  } = model
  const { extensions, stash, activate } = views
  const { scheduleBackup } = callbacks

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
    const large = ft.size > editorSettings.largeFileMb * 1024 * 1024
    const lang = large ? null : langFor(name)
    const langExt = lang ? await lang.load() : []
    // File besar tanpa language server (canvas E7).
    const lsp = large ? { ext: [], server: null } : lspFor(path, name)
    const state = EditorState.create({ doc: ft.text, extensions: extensions(langExt, ft.readonly, lsp.ext) })
    return {
      path, name, rel: relOf(path), state: markRaw(state), saved: markRaw(state.doc), mtime: ft.mtime,
      eol: ft.eol, bom: ft.bom, encoding: ft.encoding, large, readonly: ft.readonly, lang: lang?.name ?? 'Plain text',
      preview, dirty: false, server: lsp.server,
      banner: large ? { kind: 'large', title: `${name} is ${Math.round(ft.size / 1024 / 1024)} MB`, text: 'Opened as plain text without highlighting and language servers, so the window stays fast.' } : null,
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
      t.banner = { kind: 'line', title: `Line ${opts.line} no longer exists`, text: `The file has ${total} line${total === 1 ? '' : 's'} now. Opened at the end instead.` }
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

  // Edit dari search Replace dan LSP (rename, code action)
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

  // File dari Windows Explorer (S4)
  async function dropped(paths: string[]): Promise<void> {
    for (const p of paths) {
      if (!roots.value.some((r) => isInside(p, r))) {
        toast(`${baseName(p)} is outside ${rootName.value}. Kova Editor opens files from ${multi.value ? 'the folders of this workspace' : 'this folder'} only.`)
        continue
      }
      await openFile(p)
    }
  }

  return {
    openFile, originText, showInLaravelLog, originOf, goLine, editTab, editFile, applyReplace, dropped,
  }
}

export type EditorFiles = ReturnType<typeof useEditorFiles>
