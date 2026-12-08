// Pengaturan Kova Editor (MVP 4: Settings › Editor). Disimpan di
// localStorage, bukan config Kova, supaya skema config tidak berubah.
// Jendela utama dan jendela editor satu origin, jadi perubahan di Settings
// sampai ke editor lewat event `storage`.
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
  stopIdleMinutes: 0 | 10 | 30 | 60
}

const KEY = 'kova.editor.settings'
export const DEFAULTS: EditorSettings = { fontSize: 13, tabSize: 4, insertSpaces: true, formatOnSave: false, autoSave: 'off', wordWrap: false, stopIdleMinutes: 30 }

/** Nilai tersimpan → pengaturan sah (nilai aneh kembali ke default). */
export function parseSettings(raw: string | null): EditorSettings {
  let v: Partial<EditorSettings> = {}
  try { v = JSON.parse(raw ?? '{}') ?? {} } catch { v = {} }
  const num = (x: unknown, min: number, max: number, d: number) => (typeof x === 'number' && Number.isFinite(x) ? Math.min(max, Math.max(min, Math.round(x))) : d)
  return {
    fontSize: num(v.fontSize, 8, 32, DEFAULTS.fontSize),
    tabSize: num(v.tabSize, 1, 8, DEFAULTS.tabSize),
    insertSpaces: typeof v.insertSpaces === 'boolean' ? v.insertSpaces : DEFAULTS.insertSpaces,
    formatOnSave: typeof v.formatOnSave === 'boolean' ? v.formatOnSave : DEFAULTS.formatOnSave,
    autoSave: v.autoSave === 'afterDelay' || v.autoSave === 'onFocusChange' ? v.autoSave : 'off',
    wordWrap: typeof v.wordWrap === 'boolean' ? v.wordWrap : DEFAULTS.wordWrap,
    stopIdleMinutes: v.stopIdleMinutes === 0 || v.stopIdleMinutes === 10 || v.stopIdleMinutes === 60 ? v.stopIdleMinutes : DEFAULTS.stopIdleMinutes,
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
  Object.assign(editorSettings, windowOverrides)
}

export function setEditorSetting<K extends keyof EditorSettings>(key: K, value: EditorSettings[K]): void {
  editorSettings[key] = value
  try { localStorage.setItem(KEY, JSON.stringify(editorSettings)) } catch { /* tanpa storage: hanya sesi ini */ }
}

/** Ikuti perubahan dari jendela lain (Settings di jendela utama). */
export function followSettings(): () => void {
  const on = (e: StorageEvent) => { if (e.key === KEY) Object.assign(editorSettings, parseSettings(e.newValue), windowOverrides) }
  window.addEventListener('storage', on)
  return () => window.removeEventListener('storage', on)
}
