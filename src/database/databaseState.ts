// Keadaan jendela Kova Database: koneksi, status sambung, pohon objek,
// tab, kunci production, dialog, dan toast. Satu jendela = satu modul.
import { reactive } from 'vue'
import {
  type Filter, type Sort, type Connection, type DatabaseTarget, type DbError, type LockState, type SshHost,
  type TableRef, type TestResult, type TreeNode,
} from './api'

export type LiveStatus = 'idle' | 'connecting' | 'connected' | 'error'
export interface Live { status: LiveStatus; serverVersion: string | null; error: DbError | null; test: TestResult | null; testing: boolean }

export type TabKind = 'findData' | 'welcome' | 'connection' | 'object' | 'table' | 'search' | 'query' | 'structure' | 'diagram' | 'settings' | 'redis' | 'mongo' | DatabaseTool
export const databaseTools = {
  schemaDiff: 'Schema diff',
  dataCompare: 'Data compare',
  transfer: 'Data transfer',
  tabularImport: 'Import CSV / Excel',
  databaseDump: 'Database export',
} as const
export type DatabaseTool = keyof typeof databaseTools
export interface Tab {
  id: string
  kind: TabKind
  title: string
  connId: string | null
  /** Tab `object`: path node di pohon (database, schema, grup). */
  path?: string[]
  /** Tab `redis`: nomor database yang dibuka dari pohon (kosong = bawaan koneksi). */
  redisDb?: string
  table?: TableRef
  foundText?: string
  foundFilters?: Filter[]
  /** ORDER BY awal tab tabel (Open in grid dari query). */
  foundSorts?: Sort[]
  embedded?: boolean
  toolSource?: DatabaseTarget
  toolTarget?: DatabaseTarget
  /** Kolom yang disorot saat tabel dibuka dari hasil cari kolom. */
  focusColumn?: string
  /** Buka dialog Export begitu tab tabel siap (dari menu tabel di sidebar). */
  openExport?: boolean
  queryText?: string
  queryDatabase?: string
  queryPath?: string
  queryLine?: number
  queryFirstLine?: number
  queryPartial?: boolean
  querySavedText?: string
  suggestedIndex?: { name: string; column: string }
  /** Tab pratinjau (klik tunggal di pohon): diganti oleh pratinjau berikutnya. */
  preview?: boolean
}

export interface NodeState { loading: boolean; items: TreeNode[] | null; error: DbError | null }

export type FormSection = 'general' | 'ssl' | 'tunnel' | 'advanced'
export type Dialog =
  | { kind: 'new' }
  | { kind: 'env'; projectId?: string; existing?: Connection }
  | { kind: 'edit'; connId: string; section: FormSection }
  | { kind: 'import' }
  | { kind: 'unlock'; connId: string; resolve: (ok: boolean) => void }
  | { kind: 'confirm'; title: string; body: string; typeText: string | null; action: string; danger: boolean; resolve: (ok: boolean) => void }
  | { kind: 'shortcuts' }

export interface Toast { text: string; action?: { label: string; run: () => void } }

/** Aksi tab yang dipanggil pintasan global (Ctrl S, F5) dan menu. */
export interface TabCommands {
  save?: () => void
  runQuery?: () => void
  runSelection?: () => void
  runAll?: () => void
  formatQuery?: () => void
  explainQuery?: () => void
  previewQuery?: () => void
  toggleResults?: () => void
  running?: () => boolean
  dispose?: () => void
  discard?: () => void
  refresh?: () => void
  addRow?: () => void
  deleteRows?: () => void
  exportData?: () => void
  /** Redis: kosongkan database yang sedang dibuka. */
  flushDatabase?: () => void
  pending?: () => number
}

export const WELCOME: Tab = { id: 'welcome', kind: 'welcome', title: 'Welcome', connId: null }

export const db = reactive({
  connections: [] as Connection[],
  loading: true,
  loadError: null as DbError | null,
  live: {} as Record<string, Live>,
  locks: {} as Record<string, LockState>,
  nodes: {} as Record<string, NodeState>,
  expanded: {} as Record<string, boolean>,
  tabs: [WELCOME] as Tab[],
  active: 'welcome',
  /** Node terpilih di sidebar (id node). */
  selected: null as string | null,
  dialog: null as Dialog | null,
  /** Dialog Run SQL file terbuka (menu Tools, database kosong). */
  fileRunner: false,
  sshPrompt: null as { host: SshHost; answer: (ok: boolean) => void } | null,
  toast: null as Toast | null,
  now: Date.now(),
  /** Jumlah perubahan grid yang belum disimpan per tab (titik di tab). */
  pending: {} as Record<string, number>,
  /** Jumlah baris tab tabel untuk status bar (OT-09); null bila tidak dihitung. */
  rowCounts: {} as Record<string, number | null>,
  /** Posisi kursor dan jumlah statement terakhir yang dijalankan per tab query (KD-Q1). */
  queryCursor: {} as Record<string, { line: number; col: number; ran: number }>,
})

/** Tidak reaktif: fungsi, bukan data tampilan. */
export const tabCommands = new Map<string, TabCommands>()

// --- util -----------------------------------------------------------------

export function nodeId(connId: string, path: string[]): string {
  return [connId, ...path].join('\u0000')
}

export function connById(id: string | null | undefined): Connection | null {
  return (id && db.connections.find((c) => c.id === id)) || null
}

export function live(id: string): Live {
  return db.live[id] ?? { status: 'idle', serverVersion: null, error: null, test: null, testing: false }
}

export function setLive(id: string, patch: Partial<Live>): void {
  db.live[id] = { ...live(id), ...patch }
}

export function activeTab(): Tab {
  return db.tabs.find((t) => t.id === db.active) ?? db.tabs[0] ?? WELCOME
}

/** Koneksi tab aktif, atau koneksi terpilih di sidebar. */
export function currentConn(): Connection | null {
  const t = activeTab()
  if (t.connId) return connById(t.connId)
  const sel = db.selected?.split('\u0000')[0]
  return connById(sel)
}

let toastTimer: ReturnType<typeof setTimeout> | null = null
export function toast(text: string, action?: Toast['action']): void {
  db.toast = { text, action }
  if (toastTimer) clearTimeout(toastTimer)
  toastTimer = setTimeout(() => { db.toast = null }, action ? 8000 : 4500)
}

export async function copyText(text: string, done = 'Copied.'): Promise<void> {
  try {
    await navigator.clipboard.writeText(text)
    toast(done)
  } catch {
    toast("Couldn't copy to the clipboard.")
  }
}
