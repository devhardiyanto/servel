// Disimpan di localStorage supaya skema config tidak berubah; satu origin, jadi
// perubahan sampai ke editor lewat event `storage`.
import { reactive } from 'vue'

export type AutoSave = 'off' | 'afterDelay' | 'onFocusChange'
export interface EditorSettings {
  fontSize: number
  tabSize: number
  insertSpaces: boolean
  formatOnSave: boolean
  autoSave: AutoSave
  wordWrap: boolean
  /** W4: hentikan language server tanpa file terbuka setelah N menit; 0 = Never. */
  stopIdleMinutes: IdleMinutes
  /** Tanya sebelum memindah ke Recycle Bin (mati lewat "Don't ask again"). */
  confirmDelete: boolean
  /** Buka lagi tab dari terakhir kali folder ini dibuka. */
  openLastFiles: boolean
  /** File di atas ukuran ini dibuka tanpa warna dan language server. */
  largeFileMb: number
}
export type IdleMinutes = 0 | 15 | 30 | 60
export const LARGE_FILE_MB = [2, 5, 10, 20]

const KEY = 'kova.editor.settings'
export const DEFAULTS: EditorSettings = { fontSize: 13, tabSize: 4, insertSpaces: true, formatOnSave: false, autoSave: 'off', wordWrap: false, stopIdleMinutes: 30, confirmDelete: true, openLastFiles: true, largeFileMb: 5 }

/** Nilai tersimpan → pengaturan sah (nilai aneh kembali ke default). */
export function parseSettings(raw: string | null): EditorSettings {
  let v: Partial<EditorSettings> = {}
  try { v = JSON.parse(raw ?? '{}') ?? {} } catch { v = {} }
  const bool = (x: unknown, d: boolean) => (typeof x === 'boolean' ? x : d)
  const idle = v.stopIdleMinutes as number | undefined
  const num = (x: unknown, min: number, max: number, d: number) => (typeof x === 'number' && Number.isFinite(x) ? Math.min(max, Math.max(min, Math.round(x))) : d)
  return {
    fontSize: num(v.fontSize, 8, 32, DEFAULTS.fontSize),
    tabSize: num(v.tabSize, 1, 8, DEFAULTS.tabSize),
    insertSpaces: bool(v.insertSpaces, DEFAULTS.insertSpaces),
    formatOnSave: bool(v.formatOnSave, DEFAULTS.formatOnSave),
    autoSave: v.autoSave === 'afterDelay' || v.autoSave === 'onFocusChange' ? v.autoSave : 'off',
    wordWrap: bool(v.wordWrap, DEFAULTS.wordWrap),
    // Sampai v3.40.6 pilihannya 10 menit, sekarang 15.
    stopIdleMinutes: idle === 0 || idle === 15 || idle === 60 ? idle : idle === 10 ? 15 : DEFAULTS.stopIdleMinutes,
    confirmDelete: bool(v.confirmDelete, DEFAULTS.confirmDelete),
    openLastFiles: bool(v.openLastFiles, DEFAULTS.openLastFiles),
    largeFileMb: LARGE_FILE_MB.includes(v.largeFileMb as number) ? (v.largeFileMb as number) : DEFAULTS.largeFileMb,
  }
}

function read(): EditorSettings {
  try { return parseSettings(localStorage.getItem(KEY)) } catch { return { ...DEFAULTS } }
}

export const editorSettings = reactive<EditorSettings>(read())

/**
 * W1/W10: setting dari `.vscode/settings.json` dan `.code-workspace` jendela
 * ini. Menang atas Settings › Editor, hanya di jendela ini, tidak disimpan.
 */
let windowOverrides: Partial<EditorSettings> = {}
export function applyWindowOverrides(o: Partial<EditorSettings>): void {
  windowOverrides = { ...o }
  Object.assign(editorSettings, read(), windowOverrides)
}

export function setEditorSetting<K extends keyof EditorSettings>(key: K, value: EditorSettings[K]): void {
  editorSettings[key] = value
  // Hanya yang diubah: nilai dari file project (`windowOverrides`) tidak menjadi default.
  try { localStorage.setItem(KEY, JSON.stringify({ ...read(), [key]: value })) } catch { /* tanpa storage: hanya sesi ini */ }
}

/** Ikuti perubahan dari jendela lain (Settings di jendela utama). */
export function followSettings(): () => void {
  const on = (e: StorageEvent) => { if (e.key === KEY) Object.assign(editorSettings, parseSettings(e.newValue), windowOverrides) }
  window.addEventListener('storage', on)
  return () => window.removeEventListener('storage', on)
}
