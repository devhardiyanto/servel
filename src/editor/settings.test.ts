import { beforeEach, describe, expect, it, vi } from 'vitest'

const store = new Map<string, string>()
vi.stubGlobal('localStorage', { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => store.set(k, v) })
import { applyWindowOverrides, DEFAULTS, editorSettings, parseSettings, setEditorSetting } from './settings'

const saved = () => JSON.parse(store.get('kova.editor.settings') ?? '{}')
beforeEach(() => store.clear())

describe('pengaturan editor (W4)', () => {
  it('pengaturan lama mendapat default untuk pilihan baru', () => {
    expect(parseSettings('{"fontSize":15}')).toEqual({ ...DEFAULTS, fontSize: 15 })
    expect(parseSettings('{"largeFileMb":7,"confirmDelete":"no"}')).toEqual(DEFAULTS)
    expect(parseSettings('not json')).toEqual(DEFAULTS)
  })
  it('10 menit dari versi lama menjadi 15, dan Never tetap Never', () => {
    expect(parseSettings('{"stopIdleMinutes":10}').stopIdleMinutes).toBe(15)
    expect(parseSettings('{"stopIdleMinutes":60}').stopIdleMinutes).toBe(60)
    expect(parseSettings('{"stopIdleMinutes":0}').stopIdleMinutes).toBe(0)
  })
  it('nilai dari file project tidak ikut tersimpan sebagai default', () => {
    applyWindowOverrides({ tabSize: 2 })
    setEditorSetting('fontSize', 16)
    expect(saved()).toMatchObject({ fontSize: 16, tabSize: 4 })
    expect(editorSettings).toMatchObject({ fontSize: 16, tabSize: 2 })
    applyWindowOverrides({})
  })
  it('berganti file asal: setting yang tidak ada di file baru kembali ke bawaan (CR-148-03)', () => {
    applyWindowOverrides({ tabSize: 2, wordWrap: true })
    applyWindowOverrides({ tabSize: 8 })
    expect(editorSettings).toMatchObject({ tabSize: 8, wordWrap: DEFAULTS.wordWrap })
    applyWindowOverrides({})
    expect(editorSettings.tabSize).toBe(DEFAULTS.tabSize)
  })
})
