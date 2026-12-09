// Language server untuk Kova Editor (spike 2, MVP 3). Satu klien per server
// per jendela; server dijalankan Rust (`editor::lsp`) dan dimulai saat file
// pertama yang ditanganinya dibuka. File Vue dilayani dua server, tetapi
// halaman ini hanya melihat satu (Rust yang menggabungkan).
//
// MVP 3: file tetap terbuka di server selama tab-nya terbuka (bukan hanya
// saat tampil), diagnostics semua file dikumpulkan untuk panel Problems,
// server yang keluar dimulai ulang dengan jeda (supervisor), dan log server
// disimpan untuk panel Output.
import { reactive, shallowReactive } from 'vue'
import { Channel, invoke } from '@tauri-apps/api/core'
import type { ChangeSet, Extension, Text } from '@codemirror/state'
import { keymap, type EditorView } from '@codemirror/view'
import { setDiagnostics, type Diagnostic } from '@codemirror/lint'
import {
  LSPClient, LSPPlugin, Workspace, serverCompletion, hoverTooltips, signatureHelp, serverDiagnostics,
  jumpToDefinitionKeymap, findReferencesKeymap,
  type Transport, type WorkspaceFile,
} from '@codemirror/lsp-client'
import { errorCode, errorText } from './api'

export type Server = 'php' | 'typescript' | 'vue' | 'go'

const DEFAULT_LABEL: Record<Server, string> = {
  php: 'PHP', typescript: 'TypeScript: vtsls', vue: 'Vue: vue_ls + vtsls', go: 'Go: gopls',
}
/** Program yang perlu dipasang bila server tidak ada (status bar). */
export const INSTALL: Record<Server, { name: string; command: string }> = {
  php: { name: 'Intelephense', command: 'npm install -g intelephense' },
  typescript: { name: 'vtsls', command: 'npm install -g @vtsls/language-server' },
  vue: { name: 'vue-language-server and vtsls', command: 'npm install -g @vue/language-server @vtsls/language-server' },
  go: { name: 'gopls', command: 'go install golang.org/x/tools/gopls@latest' },
}

/** Server dan languageId LSP untuk nama file, atau null bila tidak ada. */
export function serverFor(name: string): { server: Server; languageId: string } | null {
  const lower = name.toLowerCase()
  if (lower.endsWith('.blade.php')) return null
  const ext = lower.slice(lower.lastIndexOf('.') + 1)
  switch (ext) {
    case 'php': return { server: 'php', languageId: 'php' }
    case 'ts': case 'mts': case 'cts': return { server: 'typescript', languageId: 'typescript' }
    case 'tsx': return { server: 'typescript', languageId: 'typescriptreact' }
    case 'js': case 'mjs': case 'cjs': return { server: 'typescript', languageId: 'javascript' }
    case 'jsx': return { server: 'typescript', languageId: 'javascriptreact' }
    case 'vue': return { server: 'vue', languageId: 'vue' }
    case 'go': return { server: 'go', languageId: 'go' }
    default: return null
  }
}
const baseOf = (p: string) => p.split(/[\\/]/).pop() ?? p

/** URI file sama dengan yang dibuat Rust (`lsp::path_uri`). */
export function pathUri(path: string): string {
  let s = path.replace(/\\/g, '/')
  if (!s.startsWith('/')) s = '/' + s
  let out = 'file://'
  for (const ch of new TextEncoder().encode(s)) {
    const c = String.fromCharCode(ch)
    if (/[A-Za-z0-9\-_.~/]/.test(c)) out += c
    else if (c === ':' && out.length <= 10) out += c
    else out += '%' + ch.toString(16).toUpperCase().padStart(2, '0')
  }
  return out
}

/** Path dari URI, dengan pemisah yang sama dengan folder root. */
export function uriPath(uri: string, sep: string): string {
  let p = decodeURIComponent(uri.replace(/^file:\/\//, ''))
  if (/^\/[A-Za-z]:/.test(p)) p = p.slice(1)
  return sep === '\\' ? p.replace(/\//g, '\\') : p
}

/** Buang HTML berbahaya dari Markdown hover (server bisa saja disusupi). */
export function sanitize(html: string): string {
  const doc = new DOMParser().parseFromString(`<div>${html}</div>`, 'text/html')
  doc.querySelectorAll('script,style,iframe,object,embed,link,meta,form,input,button,img').forEach((n) => n.remove())
  doc.querySelectorAll('*').forEach((el) => {
    for (const a of Array.from(el.attributes)) {
      const v = a.value.trim().toLowerCase()
      if (a.name.startsWith('on') || ((a.name === 'href' || a.name === 'src') && v.startsWith('javascript:'))) el.removeAttribute(a.name)
    }
  })
  return doc.body.firstElementChild?.innerHTML ?? ''
}

export interface ServerStatus {
  state: 'starting' | 'running' | 'missing' | 'stopped' | 'restarting' | 'error'
  text: string
  label: string
}
export const status = reactive<Partial<Record<Server, ServerStatus>>>({})

// ---------- diagnostics (panel Problems)
export interface LspDiag {
  range: { start: { line: number; character: number }; end: { line: number; character: number } }
  severity?: number
  message: string
  source?: string
  code?: string | number
}
export interface FileDiags { uri: string; path: string; server: Server; version: number | null; diags: LspDiag[] }
/** Diagnostics terakhir per URI dari semua server (reaktif untuk Problems). */
export const problems = shallowReactive(new Map<string, FileDiags>())

// ---------- log server (panel Output)
const LOG_MAX = 2000
export const logs = reactive<Partial<Record<Server, string[]>>>({})
function log(server: Server, line: string): void {
  const list = logs[server] ?? (logs[server] = [])
  list.push(line)
  if (list.length > LOG_MAX) list.splice(0, list.length - LOG_MAX)
}
export function clearLog(server: Server): void {
  logs[server] = []
}

function toSeverity(sev: number | undefined): Diagnostic['severity'] {
  return sev === 2 ? 'warning' : sev === 3 ? 'info' : sev === 4 ? 'hint' : 'error'
}
function lineOffset(doc: Text, p: { line: number; character: number }): number {
  if (p.line + 1 > doc.lines) return doc.length
  const l = doc.line(p.line + 1)
  return Math.min(l.to, l.from + p.character)
}
/** Diagnostics tersimpan ke view (saat tab tampil lagi). */
function showStored(uri: string, view: EditorView): void {
  const d = problems.get(uri)
  if (!d) return
  const doc = view.state.doc
  view.dispatch(setDiagnostics(view.state, d.diags.map((x) => ({
    from: lineOffset(doc, x.range.start), to: lineOffset(doc, x.range.end), severity: toSeverity(x.severity), message: x.message,
  }))))
}

type KFile = WorkspaceFile & { view: EditorView | null }

/** Workspace Kova: file terbuka di server selama tab-nya terbuka, walau
 * tidak sedang tampil di view. Saat tampil lagi, isinya disinkronkan penuh
 * bila berubah sementara tidak tampil (mis. Replace di file yang tidak aktif). */
class KovaWorkspace extends Workspace {
  files: KFile[] = []
  private versions: Record<string, number> = {}
  constructor(client: LSPClient, private display: (uri: string) => Promise<EditorView | null>) {
    super(client)
  }
  private nextVersion(uri: string): number {
    return (this.versions[uri] = (this.versions[uri] ?? -1) + 1)
  }
  syncFiles(): ReturnType<Workspace['syncFiles']> {
    const out: { changes: ChangeSet; file: WorkspaceFile; prevDoc: Text }[] = []
    for (const file of this.files) {
      if (!file.view) continue
      const plugin = LSPPlugin.get(file.view)
      if (!plugin) continue
      const changes = plugin.unsyncedChanges
      if (!changes.empty) {
        out.push({ changes, file, prevDoc: file.doc })
        file.doc = file.view.state.doc
        file.version = this.nextVersion(file.uri)
        plugin.clear()
      }
    }
    return out
  }
  openFile(uri: string, languageId: string, view: EditorView): void {
    const known = this.getFile(uri) as KFile | null
    if (known) {
      known.view = view
      if (!known.doc.eq(view.state.doc)) {
        known.doc = view.state.doc
        known.version = this.nextVersion(uri)
        if (this.client.connected) {
          this.client.notification('textDocument/didChange', { textDocument: { uri, version: known.version }, contentChanges: [{ text: known.doc.toString() }] })
        }
      }
    } else {
      const file: KFile = { uri, languageId, version: this.nextVersion(uri), doc: view.state.doc, view, getView: () => file.view }
      this.files.push(file)
      if (this.client.connected) this.client.didOpen(file)
    }
    // Plugin dibuat saat view.setState; tunggu sampai view siap.
    queueMicrotask(() => showStored(uri, view))
  }
  closeFile(uri: string, view?: EditorView): void {
    const f = this.getFile(uri) as KFile | null
    if (!f) return
    if (view && f.view === view) f.view = null
    if (!view || !isOpen(uri)) {
      this.files = this.files.filter((x) => x !== f)
      if (this.client.connected) this.client.didClose(uri)
    }
  }
  connected(): void {
    for (const f of this.files) this.client.didOpen(f)
  }
  displayFile(uri: string): Promise<EditorView | null> {
    return this.display(uri)
  }
}

interface Entry {
  server: Server
  client: LSPClient
  id: number | null
  /** Stop yang disengaja (Restart): keluarnya proses bukan crash. */
  stopping: boolean
  crashes: number[]
  timer: number
  /** W4: terakhir ada file terbuka untuk server ini (ms). */
  lastUsed: number
  /** Dihentikan karena idle; menyala lagi saat file jenis ini dibuka. */
  idle: boolean
}
const clients = new Map<Server, Entry>()
let rootUri = ''
let display: (uri: string) => Promise<EditorView | null> = async () => null
let notify: (text: string) => void = () => {}
let applyEdit: (edit: unknown) => Promise<boolean> = async () => false
let isOpenPath: (path: string) => boolean = () => false
let sep = '/'
function isOpen(uri: string): boolean {
  return isOpenPath(uriPath(uri, sep))
}

export function setupLsp(root: string, opts: {
  display: typeof display
  notify: typeof notify
  applyEdit: typeof applyEdit
  isOpen: typeof isOpenPath
}): void {
  rootUri = pathUri(root)
  sep = root.includes('\\') ? '\\' : '/'
  display = opts.display
  notify = opts.notify
  applyEdit = opts.applyEdit
  isOpenPath = opts.isOpen
}

/** Jeda restart setelah crash ke-n: 1, 2, 4, 8, 16, maks 30 detik. */
export function backoff(n: number): number {
  return Math.min(30_000, 1000 * 2 ** Math.max(0, n - 1))
}
/** Lebih dari 5 crash dalam 3 menit: berhenti mencoba. */
const CRASH_WINDOW = 3 * 60_000
const CRASH_MAX = 5

function label(e: Entry): string {
  return status[e.server]?.label ?? DEFAULT_LABEL[e.server]
}
function setStatus(e: Entry, state: ServerStatus['state'], text: string, lbl = label(e)): void {
  status[e.server] = { state, text, label: lbl }
}

function onExit(entry: Entry, code: number | null): void {
  const { server } = entry
  entry.id = null
  entry.client.disconnect()
  log(server, `[kova] ${label(entry)} exited${code === null ? '' : ` with code ${code}`}`)
  if (entry.stopping) {
    entry.stopping = false
    return
  }
  const now = Date.now()
  entry.crashes = entry.crashes.filter((t) => now - t < CRASH_WINDOW)
  entry.crashes.push(now)
  if (entry.crashes.length > CRASH_MAX) {
    setStatus(entry, 'error', `${label(entry)} stopped after ${CRASH_MAX} crashes in 3 minutes. Open the log, then click Restart.`)
    notify(`${label(entry)} keeps crashing. Kova stopped restarting it; see View log.`)
    return
  }
  const wait = backoff(entry.crashes.length)
  setStatus(entry, 'restarting', `${label(entry)} stopped unexpectedly. Restarting in ${Math.round(wait / 1000)} s.`)
  window.clearTimeout(entry.timer)
  entry.timer = window.setTimeout(() => startServer(entry), wait)
}

function startServer(entry: Entry): void {
  const { server } = entry
  setStatus(entry, 'starting', `${label(entry)} starting`)
  const handlers = new Set<(m: string) => void>()
  const channel = new Channel<string>()
  let id: number | null = null
  channel.onmessage = (m) => {
    // Pesan khusus Kova dan request server yang tidak ditangani lsp-client.
    if (m.includes('"kova/')) {
      const v = JSON.parse(m) as { method: string; params: { line?: string; code?: number | null } }
      if (v.method === 'kova/log') log(server, v.params.line ?? '')
      else if (v.method === 'kova/exit') onExit(entry, v.params.code ?? null)
      return
    }
    if (m.includes('"workspace/applyEdit"') || m.includes('"window/showMessageRequest"') || m.includes('"window/showDocument"')) {
      const v = JSON.parse(m) as { id?: number | string; method?: string; params?: { edit?: unknown } }
      if (v.id !== undefined && v.method) {
        void answerServer(v.method, v.params).then((result) => {
          if (id !== null) void invoke('lsp_send', { id, message: JSON.stringify({ jsonrpc: '2.0', id: v.id, result }) }).catch(() => {})
        })
        return
      }
    }
    for (const h of handlers) h(m)
  }
  void invoke<{ id: number; label: string } | number>('lsp_start', { server, onMessage: channel })
    .then((res) => {
      id = typeof res === 'number' ? res : res.id
      const lbl = typeof res === 'number' ? DEFAULT_LABEL[server] : res.label
      entry.id = id
      setStatus(entry, 'starting', `${lbl} starting`, lbl)
      const sid = id
      const transport: Transport = {
        send: (message) => { void invoke('lsp_send', { id: sid, message }).catch(() => {}) },
        subscribe: (h) => handlers.add(h),
        unsubscribe: (h) => handlers.delete(h),
      }
      entry.client.connect(transport)
      void entry.client.initializing.then(
        () => { if (entry.id === sid) setStatus(entry, 'running', lbl) },
        (e: unknown) => { if (entry.id === sid) setStatus(entry, 'error', `${lbl}: ${String((e as { message?: string })?.message ?? e)}`) },
      )
    })
    .catch((e: unknown) => {
      const missing = errorCode(e) === 'missing'
      setStatus(entry, missing ? 'missing' : 'error', errorText(e))
      log(server, `[kova] ${errorText(e)}`)
      if (!missing) notify(errorText(e))
    })
}

async function answerServer(method: string, params: { edit?: unknown } | undefined): Promise<unknown> {
  if (method === 'workspace/applyEdit') {
    try { return { applied: await applyEdit(params?.edit) } } catch (e) { return { applied: false, failureReason: String(e) } }
  }
  return null
}

/** Restart dari status bar atau palet (juga setelah server dipasang). */
export async function restartServer(server: Server): Promise<void> {
  const entry = clients.get(server)
  if (!entry) return
  window.clearTimeout(entry.timer)
  entry.crashes = []
  if (entry.id !== null) {
    entry.stopping = true
    const old = entry.id
    entry.id = null
    entry.client.disconnect()
    await invoke('lsp_stop', { id: old }).catch(() => {})
  }
  log(server, '[kova] restart requested')
  startServer(entry)
}

/** Klien LSP: ekstensi CodeMirror dan kemampuan tambahan untuk MVP 3. */
function makeClient(server: Server): LSPClient {
  return new LSPClient({
    rootUri,
    timeout: 10_000,
    sanitizeHTML: sanitize,
    workspace: (c) => new KovaWorkspace(c, display),
    notificationHandlers: {
      'textDocument/publishDiagnostics': (_c, params: { uri: string; version?: number; diagnostics: LspDiag[] }) => {
        if (params.diagnostics.length) problems.set(params.uri, { uri: params.uri, path: uriPath(params.uri, sep), server, version: params.version ?? null, diags: params.diagnostics })
        else problems.delete(params.uri)
        return false
      },
      'window/logMessage': (_c, params: { message: string }) => { log(server, params.message); return true },
    },
    extensions: [
      serverCompletion(),
      hoverTooltips(),
      signatureHelp(),
      // F2 (rename dengan pratinjau) dan Shift Alt F (format) ditangani Kova.
      keymap.of([...jumpToDefinitionKeymap, ...findReferencesKeymap]),
      serverDiagnostics(),
      {
        clientCapabilities: {
          textDocument: {
            documentSymbol: { hierarchicalDocumentSymbolSupport: true },
            codeAction: {
              codeActionLiteralSupport: { codeActionKind: { valueSet: ['', 'quickfix', 'refactor', 'refactor.extract', 'refactor.inline', 'refactor.rewrite', 'source', 'source.organizeImports', 'source.fixAll'] } },
              isPreferredSupport: true, dataSupport: true, resolveSupport: { properties: ['edit'] },
            },
            rename: { prepareSupport: true },
            publishDiagnostics: { relatedInformation: false, versionSupport: true },
          },
          workspace: { applyEdit: true, workspaceEdit: { documentChanges: true }, configuration: true },
        },
      },
    ],
  })
}

/** Ekstensi LSP untuk file ini (kosong bila tidak ada server untuknya). */
export function lspFor(path: string, name: string): { ext: Extension; server: Server | null } {
  const s = serverFor(name)
  if (!s) return { ext: [], server: null }
  let entry = clients.get(s.server)
  if (!entry) {
    entry = { server: s.server, client: makeClient(s.server), id: null, stopping: false, crashes: [], timer: 0, lastUsed: Date.now(), idle: false }
    clients.set(s.server, entry)
    startServer(entry)
  } else if (entry.idle) {
    entry.idle = false
    log(s.server, '[kova] a file of this type was opened; starting again')
    startServer(entry)
  }
  entry.lastUsed = Date.now()
  return { ext: entry.client.plugin(pathUri(path), s.languageId), server: s.server }
}

// ---------- W4: Stop idle servers
/** Server yang tidak punya file terbuka di jendela ini. */
function hasOpenFiles(entry: Entry): boolean {
  return entry.client.workspace.files.length > 0
}

/** Hentikan satu server idle. Ia menyala lagi saat file jenisnya dibuka. */
async function stopIdle(entry: Entry): Promise<void> {
  if (entry.id === null || entry.idle) return
  window.clearTimeout(entry.timer)
  entry.idle = true
  entry.stopping = true
  const old = entry.id
  entry.id = null
  entry.client.disconnect()
  await invoke('lsp_stop', { id: old }).catch(() => {})
  log(entry.server, '[kova] stopped while idle (no open files of this type)')
  setStatus(entry, 'stopped', `${label(entry)} stopped while idle. It starts again when you open a file of this type.`)
}

/** Stop idle (status bar, palet): semua server tanpa file terbuka, sekarang juga. */
export async function stopIdleServers(): Promise<number> {
  let n = 0
  for (const e of clients.values()) {
    if (e.id !== null && !e.idle && !hasOpenFiles(e)) {
      await stopIdle(e)
      n++
    }
  }
  return n
}

/** Dipanggil berkala: hentikan server tanpa file terbuka lebih dari `minutes` menit. */
export function checkIdle(minutes: number, now = Date.now()): void {
  for (const e of clients.values()) {
    if (hasOpenFiles(e)) {
      e.lastUsed = now
      continue
    }
    if (minutes > 0 && e.id !== null && !e.idle && now - e.lastUsed > minutes * 60_000) void stopIdle(e)
  }
}

/** Tab ditutup: tutup juga di server bila tidak sedang tampil. */
export function lspClosed(path: string): void {
  const s = serverFor(baseOf(path))
  const entry = s && clients.get(s.server)
  if (!entry) return
  const uri = pathUri(path)
  const f = entry.client.workspace.getFile(uri) as KFile | null
  if (f && !f.view) (entry.client.workspace as KovaWorkspace).closeFile(uri)
  problems.delete(uri)
}

/** Kemampuan server untuk file ini (null bila belum jalan). */
export function capabilities(path: string): Record<string, unknown> | null {
  const s = serverFor(baseOf(path))
  const entry = s && clients.get(s.server)
  if (!s || !entry || status[s.server]?.state !== 'running') return null
  return (entry.client.serverCapabilities ?? null) as Record<string, unknown> | null
}

/** Request ke server file ini, atau null bila tidak ada server yang jalan. */
export async function lspRequest<R>(path: string, method: string, params: object): Promise<R | null> {
  const s = serverFor(baseOf(path))
  const entry = s && clients.get(s.server)
  if (!s || !entry || status[s.server]?.state !== 'running') return null
  entry.client.sync()
  return entry.client.request<object, R>(method, params)
}

/** Simbol dokumen (pohon) untuk Quick Open `@` dan breadcrumbs. */
export async function documentSymbols(path: string): Promise<unknown> {
  return lspRequest(path, 'textDocument/documentSymbol', { textDocument: { uri: pathUri(path) } })
}
