import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Tab } from './editorTypes'

const api = vi.hoisted(() => ({
  writeFile: vi.fn(), readFile: vi.fn(), statFile: vi.fn(), backupPut: vi.fn(), backupDrop: vi.fn(), phpFormatter: vi.fn(), formatFile: vi.fn(),
}))
const lsp = vi.hoisted(() => ({ capabilities: vi.fn(), lspRequest: vi.fn() }))
vi.mock('@tauri-apps/plugin-dialog', () => ({ save: vi.fn() }))
const lang = vi.hoisted(() => ({ load: null as null | (() => Promise<unknown>) }))
vi.mock('./languages', () => ({ langFor: () => (lang.load ? { name: 'TypeScript', load: lang.load } : null) }))
vi.mock('./lsp', () => ({ ...lsp, INSTALL: {}, logs: {}, status: {}, problems: new Map(), restartServer: vi.fn(), lspClosed: vi.fn(), lspFor: () => ({ ext: [], server: null }), pathUri: (p: string) => p, uriPath: (p: string) => p }))
vi.mock('./api', () => ({ ...api, ENCODINGS: [], backupList: vi.fn(), errorCode: (e: unknown) => String(e).split(':')[0], errorText: (e: unknown) => String(e) }))
vi.mock('vue', async (original) => ({ ...(await original<typeof import('vue')>()), onBeforeUnmount: () => {} }))
import { editorSettings } from './settings'
import { deferred, makeModel, makeTab, settle } from './tests/fixture'
import { useEditorClose } from './useEditorClose'
import { useEditorSave } from './useEditorSave'
import { useEditorSession } from './useEditorSession'
import { useEditorTabs } from './useEditorTabs'
import { useEditorTools } from './useEditorTools'

function setup(...tabs: Tab[]) {
  const model = makeModel(tabs)
  const views = { emptyState: vi.fn(), stash: vi.fn(), activate: vi.fn(), extensions: () => [] }
  const files = { openFile: vi.fn(), editTab: vi.fn((t: Tab) => model.replaceDoc(t, 'formatted by lsp')), editFile: vi.fn() }
  const session = useEditorSession(model as never, views as never, files as never, { closeGroup: vi.fn() })
  const tools = useEditorTools(model as never, files as never)
  const save = useEditorSave(model as never, views as never, files as never, session, tools)
  const editor = useEditorTabs(model as never, views as never, save)
  return { model, files, session, save, editor, t: model.allTabs.value[0], drops: () => api.backupDrop.mock.calls.length }
}

beforeEach(() => {
  vi.stubGlobal('window', globalThis)
  for (const f of [...Object.values(api), ...Object.values(lsp)]) f.mockReset()
  for (const f of [api.backupPut, api.backupDrop, api.formatFile]) f.mockResolvedValue(null)
  api.writeFile.mockResolvedValue(2)
  lang.load = null
  Object.assign(editorSettings, { formatOnSave: false, autoSave: 'off' })
})

describe('operasi asinkron dan dialog (review PR #146)', () => {
  it('CR-146-03: mengetik saat bahasa file baru dimuat setelah rename', async () => {
    const s = setup(makeTab('a'))
    const l = deferred<unknown[]>()
    lang.load = () => l.promise
    api.statFile.mockResolvedValue(4)
    const done = s.save.onMoved('/p/a', '/p/a.ts')
    await settle()
    s.model.type(s.t, ' NEW')
    l.resolve([])
    await done
    expect(s.model.text(s.t)).toBe('a edited NEW')
    expect(s.t).toMatchObject({ path: '/p/a.ts', dirty: true, mtime: 4 })
  })
  it('CR-146-03: save selama bahasa dimuat ditulis ke path baru', async () => {
    const s = setup(makeTab('a'))
    const l = deferred<unknown[]>()
    lang.load = () => l.promise
    api.statFile.mockResolvedValue(1)
    const done = s.save.onMoved('/p/a', '/p/a.ts')
    await settle()
    await s.save.save(s.t)
    expect(api.writeFile.mock.calls[0][0]).toBe('/p/a.ts')
    l.resolve([])
    await done
  })
  it('CR-146-04: Use disk version tidak menimpa ketikan setelah tombol diklik', async () => {
    const s = setup(makeTab('a'))
    const r = deferred<unknown>()
    api.readFile.mockReturnValue(r.promise)
    const done = s.save.useDisk(s.t)
    await settle()
    s.model.type(s.t, ' NEW')
    r.resolve({ text: 'from disk', mtime: 9, eol: '\n', bom: false })
    await done
    expect(s.model.text(s.t)).toBe('a edited NEW')
    expect(s.t).toMatchObject({ dirty: true, banner: { kind: 'changed' } })
  })
  it('CR-146-05: kegagalan cadangan dilaporkan', async () => {
    const s = setup(makeTab('a'), makeTab('b'))
    api.backupPut.mockImplementation((b: { path: string }) => (b.path === '/p/a' ? Promise.reject('disk full') : Promise.resolve(null)))
    expect(await s.session.writeBackups()).toEqual([{ path: '/p/a', reason: 'disk full' }])
  })
  it('CR-146-06: dua tab yang bertanya bersamaan dijawab bergantian', async () => {
    const s = setup(makeTab('a'), makeTab('b'))
    const w = deferred<number>()
    api.writeFile.mockReturnValueOnce(w.promise)
    void s.save.save(s.t)
    await settle()
    const a = s.editor.closeTab(0, 0)
    s.model.type(s.t, ' NEW')
    const b = s.editor.closeTab(0, 1)
    await settle()
    expect(s.editor.asking.value?.title).toContain('b?')
    w.resolve(5)
    await settle()
    expect(s.editor.asking.value?.title).toContain('b?')
    s.editor.answer('discard')
    await b
    await settle()
    expect(s.editor.asking.value?.title).toContain('a?')
    s.editor.answer('cancel')
    await a
    expect(s.model.allTabs.value.map((t) => t.name)).toEqual(['a'])
  })
  it('CR-146-04: Reopen with Encoding tidak menimpa ketikan', async () => {
    const s = setup(makeTab('a', { dirty: false }))
    const r = deferred<unknown>()
    api.readFile.mockReturnValue(r.promise)
    s.model.pick.mockResolvedValue({ id: 'latin1' })
    const done = s.save.chooseEncoding('reopen')
    await settle()
    s.model.type(s.t, ' NEW')
    r.resolve({ text: 'reopened', mtime: 9, eol: '\n', bom: false, encoding: 'latin1' })
    await done
    expect(s.model.text(s.t)).toBe('a edited NEW')
    expect(s.t.encoding).toBe('utf-8')
  })
  it('CR-146-06: tab yang selesai disimpan selama menunggu giliran tidak ditanya', async () => {
    const s = setup(makeTab('a'), makeTab('b'))
    const a = s.editor.closeTab(0, 0)
    const b = s.editor.closeTab(0, 1)
    await settle()
    await s.save.save(s.model.allTabs.value[1])
    s.editor.answer('cancel')
    await Promise.all([a, b])
    expect(s.editor.asking.value).toBeNull()
    expect(s.model.allTabs.value.map((t) => t.name)).toEqual(['a'])
  })
})

describe('menutup jendela bila cadangan gagal (CR-146-05)', () => {
  const full = () => api.backupPut.mockRejectedValue('disk full')
  function closing(...tabs: Tab[]) {
    const s = setup(...tabs)
    return { ...s, close: useEditorClose(s.model as never, s.session, s.save) }
  }
  it('cadangan berhasil: langsung menutup tanpa bertanya', async () => {
    const s = closing(makeTab('a'))
    expect(await s.close.mayClose()).toBe(true)
    expect(s.close.problem.value).toBeNull()
  })
  it('ketikan selama cadangan ditulis ikut dicadangkan', async () => {
    const s = closing(makeTab('a'))
    const w = deferred<null>()
    api.backupPut.mockReturnValueOnce(w.promise)
    const may = s.close.mayClose()
    await settle()
    s.model.type(s.t, ' NEW')
    w.resolve(null)
    expect(await may).toBe(true)
    expect(api.backupPut.mock.lastCall?.[0].text).toBe('a edited NEW')
  })
  it('gagal: menunggu pilihan, dan Keep open membatalkan', async () => {
    const s = closing(makeTab('a'), makeTab('b', { dirty: false }))
    full()
    const may = s.close.mayClose()
    await settle()
    expect(s.close.problem.value).toMatchObject({ files: ['a'], reason: 'disk full' })
    // Klik tutup kedua tidak membuka dialog lain dan tidak menutup jendela.
    expect(await s.close.mayClose()).toBe(false)
    s.close.choose('cancel')
    expect(await may).toBe(false)
  })
  it('Try again bertanya lagi sampai berhasil', async () => {
    const s = closing(makeTab('a'))
    full()
    const may = s.close.mayClose()
    await settle()
    s.close.choose('retry')
    await settle()
    expect(s.close.problem.value).not.toBeNull()
    api.backupPut.mockResolvedValue(null)
    s.close.choose('retry')
    expect(await may).toBe(true)
  })
  it('Save all menyimpan lalu menutup; bila gagal disimpan, bertanya lagi', async () => {
    const s = closing(makeTab('a'))
    full()
    api.writeFile.mockRejectedValueOnce('denied: read-only').mockResolvedValue(2)
    const may = s.close.mayClose()
    await settle()
    s.close.choose('save')
    await settle()
    expect(s.close.problem.value).not.toBeNull()
    s.close.choose('save')
    expect(await may).toBe(true)
    expect(s.t.dirty).toBe(false)
  })
  it('menutup dengan kehilangan perubahan harus dipilih', async () => {
    const s = closing(makeTab('a'))
    full()
    const may = s.close.mayClose()
    await settle()
    s.close.choose('discard')
    expect(await may).toBe(true)
  })
  it('kegagalan cadangan berkala disebut sekali', async () => {
    vi.useFakeTimers()
    const s = setup(makeTab('a'))
    full()
    for (let i = 0; i < 3; i++) {
      s.session.scheduleBackup()
      await vi.advanceTimersByTimeAsync(1100)
    }
    expect(s.model.toast).toHaveBeenCalledOnce()
    vi.useRealTimers()
  })
})
