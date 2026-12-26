import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'
import { EditorState } from '@codemirror/state'
import type { Tab } from './editorTypes'

const disk = vi.hoisted(() => ({ write: vi.fn(), read: vi.fn(), drop: vi.fn() }))
vi.mock('@tauri-apps/plugin-dialog', () => ({ save: vi.fn() }))
vi.mock('./languages', () => ({ langFor: () => null }))
vi.mock('./lsp', () => ({ logs: {}, status: {}, restartServer: vi.fn(), lspClosed: vi.fn(), lspFor: vi.fn() }))
vi.mock('./api', () => ({
  writeFile: disk.write, readFile: disk.read, backupDrop: disk.drop, statFile: vi.fn(), ENCODINGS: [],
  errorCode: (e: unknown) => String(e).split(':')[0], errorText: (e: unknown) => String(e),
}))
vi.mock('vue', async (original) => ({ ...(await original<typeof import('vue')>()), onBeforeUnmount: () => {} }))
import { useEditorNotices } from './useEditorNotices'
import { useEditorSave } from './useEditorSave'

function tab(name: string): Tab {
  const state = EditorState.create({ doc: `${name} edited` })
  return {
    path: `/p/${name}`, name, rel: name, state, saved: EditorState.create({ doc: name }).doc, mtime: 1, eol: '\n', bom: false, encoding: 'utf-8',
    large: false, readonly: false, lang: 'Plain text', preview: false, dirty: true, banner: null, server: null, restored: true,
  }
}
function setup(...names: string[]) {
  const allTabs = ref(names.map(tab))
  const model = {
    allTabs, current: ref(null), docOf: (t: Tab) => t.state, viewOf: () => null, toast: vi.fn(), indexStale: ref(false), editTick: ref(0), dirtyCount: ref(0),
    replaceDoc: (t: Tab, text: string) => { t.state = EditorState.create({ doc: text }) },
    panelOpen: ref(false), panelTab: ref('problems'), outputServer: ref(null), locate: () => null,
  }
  const tools = { formatting: new Set(), isPhp: () => false }
  const save = useEditorSave(model as never, {} as never, {} as never, { scheduleBackup: vi.fn() } as never, tools as never)
  const notices = useEditorNotices(model as never, save, { closeTab: vi.fn(), showInLaravelLog: vi.fn() })
  const edit = (i: number) => { allTabs.value[i].state = EditorState.create({ doc: 'newer edit' }); allTabs.value[i].dirty = true }
  const names_ = () => notices.restored.value.map((t) => t.name)
  return { tabs: allTabs, save, notices, edit, names: names_ }
}

beforeEach(() => {
  disk.write.mockReset().mockResolvedValue(2)
  disk.read.mockReset().mockResolvedValue({ text: 'from disk', mtime: 3, eol: '\n', bom: false })
  disk.drop.mockReset().mockResolvedValue(undefined)
})

describe('file yang kembali dari sesi sebelumnya (CR-145-02)', () => {
  it('edit baru setelah Save all bukan lagi file pulihan', async () => {
    const s = setup('a', 'b')
    await s.notices.saveRestored()
    expect(s.names()).toEqual([])
    s.edit(0)
    expect(s.names()).toEqual([])
  })
  it('Save satu file hanya mengeluarkan file itu, dan Discard tidak menyentuh edit barunya', async () => {
    const s = setup('a', 'b')
    await s.save.save(s.tabs.value[0] as Tab)
    s.edit(0)
    expect(s.names()).toEqual(['b'])
    await s.notices.discardRestored()
    expect(s.tabs.value[0].state.doc.toString()).toBe('newer edit')
    expect(s.tabs.value[1].state.doc.toString()).toBe('from disk')
  })
  it('file yang gagal disimpan tetap ada di daftar', async () => {
    disk.write.mockImplementation((path: string) => (path === '/p/a' ? Promise.reject('denied: read-only') : Promise.resolve(2)))
    const s = setup('a', 'b')
    await s.notices.saveRestored()
    expect(s.names()).toEqual(['a'])
    expect(disk.drop).toHaveBeenCalledTimes(1)
  })
  it('file yang gagal dibaca saat Discard tetap ada di daftar beserta cadangannya', async () => {
    disk.read.mockImplementation((path: string) => (path === '/p/a' ? Promise.reject('gone') : Promise.resolve({ text: 'x', mtime: 3, eol: '\n', bom: false })))
    const s = setup('a', 'b')
    await s.notices.discardRestored()
    expect(s.names()).toEqual(['a'])
    expect(disk.drop.mock.calls.map((c) => c[0])).toEqual(['/p/b'])
  })
})
