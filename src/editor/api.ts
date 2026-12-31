// Perintah Rust untuk Kova Editor (src-tauri/src/editor). Semua path dicek
// di Rust terhadap folder milik jendela ini.
import { Channel, invoke } from '@tauri-apps/api/core'
import { ref } from 'vue'

export interface DirEntry { name: string; path: string; dir: boolean }
export interface FileText {
  text: string
  eol: '\n' | '\r\n'
  bom: boolean
  /** Label encoding dari Rust (`utf-8`, `utf-16le`, `windows-1252`, ...). */
  encoding: string
  mtime: number
  size: number
  large: boolean
  readonly: boolean
}

export const editorRoot = () => invoke<string>('editor_root')
export const listDir = (path: string) => invoke<DirEntry[]>('editor_list_dir', { path })
/** Index Quick Open: `files[i]` relatif ke `folders[i]` (workspace bisa beberapa folder). */
export const indexFiles = () => invoke<{ folders: string[]; files: string[][] }>('editor_index')
export const readFile = (path: string, encoding: string | null = null) => invoke<FileText>('editor_read', { path, encoding })
export const writeFile = (path: string, text: string, eol: string, bom: boolean, encoding: string, expectedMtime: number | null) =>
  invoke<number>('editor_write', { path, text, eol, bom, encoding, expectedMtime })
export const statFile = (path: string) => invoke<number | null>('editor_stat', { path })
export const showMain = () => invoke<void>('editor_show_main')
export interface Backup { path: string; text: string; eol: '\n' | '\r\n'; bom: boolean; encoding?: string | null; mtime: number | null }
export const backupPut = (backup: Backup) => invoke<void>('editor_backup_put', { backup })
export const backupDrop = (path: string) => invoke<void>('editor_backup_drop', { path })
export const backupList = () => invoke<Backup[]>('editor_backup_list')
export const editorInfo = () => invoke<{ webview: string; os: string }>('editor_info')
/** Asal file yang dibuka dari luar editor (baris info di atas editor, canvas NC3). */
export type OpenOrigin = 'link' | 'laravel-log'
export const openEditor = (
  folder: string,
  file: string | null = null,
  line: number | null = null,
  origin: OpenOrigin | null = null,
  note: string | null = null,
) => invoke<string>('editor_open', { folder, file, line, origin, note })
/** Jendela utama Kova di Logs › Laravel log project yang memuat `file`. */
export const showLaravelLog = (file: string) => invoke<void>('editor_show_laravel_log', { file })

// Workspace dan Kova (MVP 4).
export interface WorkspaceInfo { name: string; folders: string[]; single: boolean }
export const editorWorkspace = () => invoke<WorkspaceInfo>('editor_workspace')
/** `source`: `''` bila memang tanpa file asal; `null` berarti dicari dari foldernya. */
export const openWorkspace = (name: string, folders: string[], source: string | null = null) => invoke<string>('editor_open_workspace', { name, folders, source })
/** Item Recent: dengan `source`, setting dari file `.code-workspace` tetap dipakai. */
export const openRecentItem = (r: { name: string; folders: string[]; workspace: boolean; source: string | null }) =>
  r.workspace || r.source ? openWorkspace(r.name, r.folders, r.source) : openEditor(r.folders[0])
/** W10: setting yang dipakai dan tidak dipakai, dengan alasannya. */
export interface SettingItem { key: string; value: string; reason: string }
export interface AppliedSettings { sources: string[]; used: SettingItem[]; notUsed: SettingItem[]; overrides: Record<string, unknown> }
export const appliedSettings = () => invoke<AppliedSettings>('editor_applied_settings')
export const codeWorkspaceSettings = (path: string) => invoke<AppliedSettings>('editor_code_workspace_settings', { path })
/** Daftar teks untuk "Copy list" (dibandingkan dengan setup VS Code). */
export function appliedText(a: AppliedSettings): string {
  const lines = [`Settings from ${a.sources.join(', ') || 'no file'}`, '', `Used (${a.used.length})`]
  for (const i of a.used) lines.push(`  ${i.key} = ${i.value}`)
  lines.push('', `Not used (${a.notUsed.length})`)
  for (const i of a.notUsed) lines.push(`  ${i.key} = ${i.value}  (${i.reason})`)
  return lines.join('\n')
}
export interface WsFolder { name: string; path: string; exists: boolean; unsupported: string | null; /** Path seperti di file `.code-workspace`. */ written?: string }
export interface WorkspaceStatus { open: boolean; languageServers: number; languageServersMb: number; devServersMb: number }
export const workspaceStatus = (folders: string[], projectIds: string[]) => invoke<WorkspaceStatus>('editor_workspace_status', { folders, projectIds })
export const kovaGroups = () => invoke<{ id: string; name: string; folders: WsFolder[]; source: string | null }[]>('editor_kova_groups')
/** Path sebenarnya: symlink dan ejaan huruf diselesaikan. `null`: tidak ada atau tidak bisa dibaca. */
export const realPaths = (paths: string[]) => invoke<(string | null)[]>('editor_real_paths', { paths })
export const readCodeWorkspace = (path: string) => invoke<{ name: string; folders: WsFolder[]; ignored: string[] }>('editor_read_code_workspace', { path })
export interface Task { label: string; detail: string; command: string; cwd: string; source: string }
export const listTasks = () => invoke<Task[]>('editor_tasks')

// Operasi file di Explorer (MVP 1). Rust mengembalikan path hasil.
export const createEntry = (path: string, dir: boolean) => invoke<string>('editor_create', { path, dir })
export const renameEntry = (from: string, to: string) => invoke<string>('editor_rename', { from, to })
export const copyEntry = (from: string, toDir: string) => invoke<string>('editor_copy', { from, toDir })
export const trashEntries = (paths: string[]) => invoke<void>('editor_trash', { paths })
export const untrashEntries = (paths: string[]) => invoke<void>('editor_untrash', { paths })
export function watchFolder(onChange: (paths: string[]) => void): Promise<void> {
  const ch = new Channel<string[]>()
  ch.onmessage = onChange
  return invoke<void>('editor_watch', { onChange: ch })
}

/** Encoding yang bisa dipilih (sama dengan `editor::encoding::ENCODINGS`). */
export const ENCODINGS: { id: string; label: string }[] = [
  { id: 'utf-8', label: 'UTF-8' },
  { id: 'utf-16le', label: 'UTF-16 LE' },
  { id: 'utf-16be', label: 'UTF-16 BE' },
  { id: 'windows-1252', label: 'Western (Windows 1252)' },
  { id: 'iso-8859-1', label: 'Western (ISO 8859-1)' },
  { id: 'windows-1251', label: 'Cyrillic (Windows 1251)' },
  { id: 'shift_jis', label: 'Japanese (Shift JIS)' },
  { id: 'gbk', label: 'Chinese Simplified (GBK)' },
  { id: 'euc-kr', label: 'Korean (EUC-KR)' },
]
export function encodingLabel(id: string, bom: boolean): string {
  if (id === 'utf-8') return bom ? 'UTF-8 with BOM' : 'UTF-8'
  return ENCODINGS.find((e) => e.id === id)?.label ?? id
}

// Search seluruh workspace (MVP 2), lihat `editor::search`.
export interface SearchQuery {
  pattern: string
  regex: boolean
  caseSensitive: boolean
  wholeWord: boolean
  include: string
  exclude: string
  replace: string | null
  /** Cari juga di file yang dilewati .gitignore. */
  ignored: boolean
}
export interface SearchHit { line: number; ranges: [number, number][]; found: string[]; replaced: string[] | null; preview: string; offset: number }
export type SearchMsg =
  | { file: string; hits: SearchHit[] }
  | { done: true; files: number; matches: number; truncated: boolean; cancelled: boolean }
  | { error: string }
export function searchWorkspace(query: SearchQuery, onMsg: (m: SearchMsg) => void): Promise<number> {
  const ch = new Channel<SearchMsg>()
  ch.onmessage = onMsg
  return invoke<number>('editor_search', { query, onResult: ch })
}
export const cancelSearch = () => invoke<void>('editor_search_cancel')

// Formatter PHP dari project (MVP 3): Pint, PHP-CS-Fixer, phpcbf di vendor/bin.
export const phpFormatter = (path: string) => invoke<string | null>('editor_php_formatter', { path })
export const formatFile = (path: string) => invoke<string | null>('editor_format_file', { path })

/** Kode error dari Rust ("conflict: …" → "conflict"). */
export function errorCode(e: unknown): string {
  const m = /^([a-z-]+):/.exec(String(e))
  return m ? m[1] : ''
}
export function errorText(e: unknown): string {
  return String(e).replace(/^[a-z-]+:\s*/, '')
}

/** Tombol Open in Kova Editor; bawaan menyala, bisa dimatikan di Settings › General. */
const FLAG = 'kova.editorSpike'
function readFlag(): boolean {
  try { return localStorage.getItem(FLAG) !== '0' } catch { return true }
}
export const editorSpike = ref(readFlag())
export function setEditorSpike(on: boolean): void {
  editorSpike.value = on
  try { localStorage.setItem(FLAG, on ? '1' : '0') } catch { /* tanpa storage: hanya sesi ini */ }
}
