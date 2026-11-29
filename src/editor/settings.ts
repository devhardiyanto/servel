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
}

const KEY = 'kova.editor.settings'
export const DEFAULTS: EditorSettings = { fontSize: 13, tabSize: 4, insertSpaces: true, formatOnSave: false, autoSave: 'off', wordWrap: false }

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
  }
}

function read(): EditorSettings {
  try { return parseSettings(localStorage.getItem(KEY)) } catch { return { ...DEFAULTS } }
}

export const editorSettings = reactive<EditorSettings>(read())

export function setEditorSetting<K extends keyof EditorSettings>(key: K, value: EditorSettings[K]): void {
  editorSettings[key] = value
  try { localStorage.setItem(KEY, JSON.stringify(editorSettings)) } catch { /* tanpa storage: hanya sesi ini */ }
}

/** Ikuti perubahan dari jendela lain (Settings di jendela utama). */
export function followSettings(): () => void {
  const on = (e: StorageEvent) => { if (e.key === KEY) Object.assign(editorSettings, parseSettings(e.newValue)) }
  window.addEventListener('storage', on)
  return () => window.removeEventListener('storage', on)
}
