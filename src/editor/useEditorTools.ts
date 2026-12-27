import { computed, markRaw, ref } from 'vue'
import { EditorState, type Text } from '@codemirror/state'
import { type PreviewFile } from './EditPreview.vue'
import { readFile, errorText, phpFormatter, formatFile } from './api'
import {
  INSTALL, capabilities, lspRequest, pathUri, problems, restartServer, status as lspStatus, uriPath,
  type LspDiag,
} from './lsp'
import { editorSettings } from './settings'
import { minimalChange, previewLines, workspaceEditFiles, type TextEdit } from './edits'
import type { Group, Tab } from './editorTypes'
import type { EditorModel } from './useEditorModel'
import type { EditorFiles } from './useEditorFiles'

export function useEditorTools(model: EditorModel, files: EditorFiles) {
  const {
    relOf, sep, focused, current, activeOf, tabByPath, viewOf, docOf, panelOpen, panelTab,
    outputServer, togglePanel, toast, menu, pick,
  } = model
  const { editTab, editFile } = files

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

  // LSP: rename dengan pratinjau, code action, format
  function isPhp(t: Tab): boolean {
    return /\.php$/i.test(t.name) && !/\.blade\.php$/i.test(t.name)
  }
  function projectFormatter(path: string): Promise<string | null> {
    return phpFormatter(path).catch(() => null)
  }
  const formatting = new Set<string>()
  /**
   * Formatter project (Pint, PHP-CS-Fixer, phpcbf) pada file yang baru disimpan.
   * `written`: isi yang ditulis. Hasil formatter hanya masuk ke tab bila isinya masih itu.
   */
  async function runProjectFormatter(t: Tab, name: string, written: Text): Promise<void> {
    const { path } = t
    formatting.add(path)
    try {
      await formatFile(path)
      const ft = await readFile(path, t.encoding)
      if (t.path !== path) return
      if (!docOf(t).doc.eq(written)) {
        t.saved = markRaw(EditorState.create({ doc: ft.text }).doc)
        t.mtime = ft.mtime
        t.dirty = !docOf(t).doc.eq(t.saved)
        if (t.dirty) toast(`${name} formatted ${t.name} on disk while you typed. Your text is unchanged; save again to format it.`)
        return
      }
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
      window.setTimeout(() => formatting.delete(path), 500)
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
    const before = docOf(t).doc
    try {
      const edits = await withTimeout(lspRequest<TextEdit[]>(t.path, 'textDocument/formatting', {
        textDocument: { uri: pathUri(t.path) }, options: { tabSize: editorSettings.tabSize, insertSpaces: editorSettings.insertSpaces },
      }), onSave ? 3000 : 10000)
      if (!edits?.length) return
      // Posisi edit dihitung server dari isi lama.
      if (docOf(t).doc.eq(before)) editTab(t, edits)
      else if (!onSave) toast(`${t.name} changed while it was being formatted. Try again.`)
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
  const bulb = ref<{ key: number; top: number; left: number } | null>(null)
  /** Baris kursor punya code action; posisinya dihitung ulang saat digulir. */
  let bulbOn: { g: Group; state: EditorState } | null = null
  let bulbTimer = 0
  let bulbSeq = 0
  function scheduleBulb(): void {
    window.clearTimeout(bulbTimer)
    bulb.value = null
    bulbOn = null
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
    bulbOn = { g, state: st }
    placeBulb()
  }
  /** Di celah antara nomor baris dan tanda lipat; hilang bila barisnya tidak terlihat. */
  function placeBulb(): void {
    const v = bulbOn?.g.view
    if (!bulbOn || !v || v.state !== bulbOn.state) { bulb.value = null; return }
    const at = v.coordsAtPos(v.state.doc.lineAt(v.state.selection.main.head).from)
    const box = v.dom.closest('.ke-group')?.getBoundingClientRect()
    const nums = v.dom.querySelector('.cm-lineNumbers')?.getBoundingClientRect()
    const view = v.scrollDOM.getBoundingClientRect()
    if (!at || !box || !nums || at.top < view.top - 4 || at.bottom > view.bottom + 4) { bulb.value = null; return }
    bulb.value = { key: bulbOn.g.key, top: at.top - box.top + (at.bottom - at.top) / 2 - 8, left: nums.right - box.left - 15 }
  }
  let bulbFrame = 0
  function moveBulb(): void {
    if (!bulbOn) return
    cancelAnimationFrame(bulbFrame)
    bulbFrame = requestAnimationFrame(placeBulb)
  }

  return {
    lspOf, lspText, lspMenu, problemCounts, isPhp, projectFormatter, formatting, runProjectFormatter,
    formatTab, applyWorkspaceEdit, prompting, endPrompt, vSelect, preview, renameSymbol, applyPreview,
    showCodeActions, bulb, scheduleBulb, moveBulb,
  }
}

export type EditorTools = ReturnType<typeof useEditorTools>
