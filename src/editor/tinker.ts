// Tinker di Kova Editor (KE1 K6): perintah Rust (`editor::tinker`) dan
// keadaan tab Tinker jendela ini. Kode hanya dijalankan dari Run / Ctrl Enter.
import { invoke } from '@tauri-apps/api/core'
import { reactive } from 'vue'

export interface TinkerError { class: string; message: string; line: number; file: string | null; fileLine: number | null }
export interface TinkerStmt {
  code: string
  line: number
  status: 'value' | 'none' | 'error' | 'skipped' | 'pending'
  value: string | null
  output: string
  error: TinkerError | null
  cut: boolean
}
export interface TinkerRun {
  statements: TinkerStmt[]
  ms: number
  bootedMs: number | null
  php: string
  timedOut: boolean
  ended: string | null
  truncated: boolean
}
export interface TinkerInfo { reason: string | null; running: boolean; php: string | null }

/** Sama dengan `RUN_TIMEOUT` dan `MAX_OUTPUT` di tinker.rs (hanya untuk teks). */
export const RUN_TIMEOUT_S = 30
export const MAX_OUTPUT_KB = 256

export const tinkerCheck = (folder: string) => invoke<TinkerInfo>('tinker_check', { folder })
/** `from`/`to`: pilihan dalam offset CodeMirror; sama = seluruh isi tab. */
export const tinkerRun = (folder: string, text: string, from: number, to: number) => invoke<TinkerRun>('tinker_run', { folder, text, from, to })
export const tinkerStop = (folder: string) => invoke<void>('tinker_stop', { folder })

/** Tab Tinker jendela ini: folder project dan apakah sedang ditampilkan. */
export const tinkerTab = reactive({ folder: null as string | null, shown: false })

export function openTinker(folder: string): void {
  tinkerTab.folder = folder
  tinkerTab.shown = true
}
export function hideTinker(): void {
  tinkerTab.shown = false
}

/** Baris pertama kode untuk ditampilkan di hasil (`› Customer::where(...)`). */
export function shortCode(code: string, max = 60): string {
  const first = code.trim().split('\n')[0].trim()
  const more = code.trim().includes('\n')
  const s = first.length > max ? `${first.slice(0, max - 1)}…` : first
  return more && s === first ? `${s} …` : s
}

const KEY = 'kova.tinker.'
export function loadScratch(folder: string, name: string): string {
  try {
    const v = localStorage.getItem(KEY + folder.toLowerCase())
    if (v !== null) return v
  } catch { /* tanpa storage: isi awal */ }
  return `// Tinker scratch for ${name}. Ctrl Enter runs the selection, or the whole tab when nothing is selected.\n// The code runs in this project on this PC through php artisan tinker.\n\n`
}
export function saveScratch(folder: string, text: string): void {
  try { localStorage.setItem(KEY + folder.toLowerCase(), text) } catch { /* tanpa storage: hanya sesi ini */ }
}
