import { beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, ref } from 'vue'

vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => undefined })
vi.stubGlobal('document', { title: '' })
type Reply = { ok: (v: unknown) => void; fail: (e: unknown) => void }
const calls: Record<string, Reply[]> = { editor_applied_settings: [], editor_workspace: [] }
vi.mock('@tauri-apps/api/core', () => ({ Channel: class {}, invoke: (cmd: string) => new Promise((ok, fail) => calls[cmd].push({ ok, fail })) }))
import { DEFAULTS, editorSettings } from './settings'
import { useEditorSource } from './useEditorSource'

const tick = () => new Promise((r) => setTimeout(r, 0))
const settings = (overrides: object) => ({ sources: [], used: [], notUsed: [], overrides })
const [A, B] = [settings({ formatOnSave: true }), settings({ formatOnSave: false, tabSize: 2 })]
const ws = (name: string) => ({ name, folders: ['/a', '/b'], single: false })

describe('CR-148-08: file asal berganti selagi setting dimuat', () => {
  const toast = vi.fn()
  const wsName = ref('')
  const make = () => useEditorSource({ wsName, multi: ref(true), rootName: computed(() => wsName.value), toast } as never)
  beforeEach(() => { calls.editor_applied_settings.length = calls.editor_workspace.length = 0; toast.mockClear(); wsName.value = '' })
  const applied = (i: number) => calls.editor_applied_settings[i]

  it('A lalu B: jawaban A yang terlambat diabaikan', async () => {
    const s = make()
    void s.loadApplied(); void s.loadApplied()
    applied(1).ok(B); await tick()
    applied(0).ok(A); await tick()
    expect(editorSettings).toMatchObject({ formatOnSave: false, tabSize: 2 })
    expect(s.applied.value).toEqual(B)
  })
  it('A, B, lalu A lagi: yang berlaku permintaan terakhir, dan setting B tidak tertinggal', async () => {
    const s = make()
    void s.loadApplied(); void s.loadApplied(); void s.loadApplied()
    applied(2).ok(A); await tick()
    applied(1).ok(B); applied(0).fail('gone'); await tick()
    expect(editorSettings).toMatchObject({ formatOnSave: true, tabSize: DEFAULTS.tabSize })
    expect(toast).not.toHaveBeenCalled()
  })
  it('CR-148-12: setting A tidak aktif sebentar pun setelah pergantian ke B dimulai', async () => {
    const s = make()
    void s.refreshWorkspace(); calls.editor_workspace[0].ok(ws('A')); await tick()
    void s.refreshWorkspace()
    applied(0).ok(settings({ formatOnSave: true, tabSize: 8 })); await tick()
    expect(editorSettings.tabSize).not.toBe(8)
    expect(s.applied.value).toBeNull()
    calls.editor_workspace[1].ok(ws('B')); await tick()
    applied(1).ok(B); await tick()
    expect(editorSettings).toMatchObject({ formatOnSave: false, tabSize: 2 })
    expect(wsName.value).toBe('B')
  })
  it('nama workspace mengikuti aturan yang sama', async () => {
    const s = make()
    void s.refreshWorkspace(); void s.refreshWorkspace()
    calls.editor_workspace[1].ok(ws('B')); await tick()
    calls.editor_workspace[0].ok(ws('A')); await tick()
    expect(wsName.value).toBe('B')
    expect(document.title).toBe('B (Workspace) · Kova Editor')
    expect(calls.editor_applied_settings).toHaveLength(1)
  })
  it('gagal memuat: setting file sebelumnya dilepas dan pengguna diberi tahu', async () => {
    const s = make()
    void s.loadApplied(); applied(0).ok(B); await tick()
    void s.loadApplied(); applied(1).fail('gone'); await tick()
    expect(editorSettings.tabSize).toBe(DEFAULTS.tabSize)
    expect(s.applied.value).toBeNull()
    expect(toast).toHaveBeenCalledOnce()
  })
})
