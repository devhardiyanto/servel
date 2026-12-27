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
const written = (i: number) => api.writeFile.mock.calls[i][1] as string

beforeEach(() => {
  vi.stubGlobal('window', globalThis)
  for (const f of [...Object.values(api), ...Object.values(lsp)]) f.mockReset()
  for (const f of [api.backupPut, api.backupDrop, api.formatFile]) f.mockResolvedValue(null)
  api.writeFile.mockResolvedValue(2)
  lang.load = null
  Object.assign(editorSettings, { formatOnSave: false, autoSave: 'off' })
})

describe('mengetik selama save', () => {
  it('yang diketik tetap ditandai dan cadangannya tidak dihapus', async () => {
    const s = setup(makeTab('a'))
    const w = deferred<number>()
    api.writeFile.mockReturnValueOnce(w.promise)
    const done = s.save.save(s.t)
    await settle()
    s.model.type(s.t, ' B')
    w.resolve(5)
    expect(await done).toBe(true)
    expect(written(0)).toBe('a edited')
    expect(s.model.text(s.t)).toBe('a edited B')
    expect(s.t).toMatchObject({ dirty: true, mtime: 5 })
    expect(s.drops()).toBe(0)
  })
  it('tanpa ketikan baru tab menjadi bersih dan cadangannya dihapus', async () => {
    const s = setup(makeTab('a'))
    await s.save.save(s.t)
    await settle()
    expect(s.t.dirty).toBe(false)
    expect(s.drops()).toBe(1)
  })
  it('gagal menulis: tetap ditandai, cadangan tetap ada', async () => {
    const s = setup(makeTab('a'))
    api.writeFile.mockRejectedValueOnce('denied: read-only')
    expect(await s.save.save(s.t)).toBe(false)
    expect(s.t.dirty).toBe(true)
    expect(s.t.banner?.kind).toBe('error')
    expect(s.drops()).toBe(0)
  })
})

describe('antrean per tab', () => {
  it('save kedua menunggu dan memakai mtime dari save pertama', async () => {
    const s = setup(makeTab('a'))
    const w = deferred<number>()
    api.writeFile.mockReturnValueOnce(w.promise).mockResolvedValueOnce(9)
    const one = s.save.save(s.t)
    await settle()
    s.model.type(s.t, ' B')
    const two = s.save.save(s.t)
    await settle()
    expect(api.writeFile).toHaveBeenCalledTimes(1)
    w.resolve(5)
    await Promise.all([one, two])
    expect(written(1)).toBe('a edited B')
    expect(api.writeFile.mock.calls[1][5]).toBe(5)
    expect(s.t).toMatchObject({ dirty: false, mtime: 9, banner: null })
  })
  it('save berulang tanpa perubahan hanya menulis sekali', async () => {
    const s = setup(makeTab('a'))
    await Promise.all([s.save.save(s.t), s.save.save(s.t), s.save.save(s.t)])
    expect(api.writeFile).toHaveBeenCalledTimes(1)
  })
  it('save setelah save yang gagal tetap berjalan', async () => {
    const s = setup(makeTab('a'))
    api.writeFile.mockRejectedValueOnce('denied: x')
    const [one, two] = await Promise.all([s.save.save(s.t), s.save.save(s.t)])
    expect([one, two, s.t.dirty]).toEqual([false, true, false])
  })
  it('file lain tidak ikut menunggu', async () => {
    const s = setup(makeTab('a'), makeTab('b'))
    api.writeFile.mockImplementation((p: string) => (p === '/p/a' ? new Promise(() => {}) : Promise.resolve(3)))
    void s.save.save(s.t)
    expect(await s.save.save(s.model.allTabs.value[1])).toBe(true)
  })
  it('perubahan mtime dari save sendiri tidak dianggap perubahan dari luar', async () => {
    const s = setup(makeTab('a'))
    const w = deferred<number>()
    api.writeFile.mockReturnValueOnce(w.promise)
    api.statFile.mockResolvedValue(5)
    const done = s.save.save(s.t)
    await settle()
    await s.save.onDiskChange(['/p/a'])
    expect(s.t.banner).toBeNull()
    w.resolve(5)
    await done
  })
})

describe('dipindah selama save', () => {
  it('status file di path baru tidak memakai hasil dari path lama', async () => {
    const s = setup(makeTab('a'))
    const w = deferred<number>()
    api.writeFile.mockReturnValueOnce(w.promise)
    const done = s.save.save(s.t)
    await settle()
    Object.assign(s.t, { path: '/p/new', mtime: 7 })
    w.resolve(5)
    await done
    expect(s.t).toMatchObject({ dirty: true, mtime: 7 })
  })
})

describe('format on save', () => {
  it('formatter project tidak menghapus yang diketik selama ia berjalan', async () => {
    editorSettings.formatOnSave = true
    const s = setup(makeTab('a.php'))
    const f = deferred<null>()
    api.phpFormatter.mockResolvedValue('Laravel Pint')
    api.formatFile.mockReturnValue(f.promise)
    api.readFile.mockResolvedValue({ text: 'formatted', mtime: 8 })
    const done = s.save.save(s.t)
    await settle()
    s.model.type(s.t, ' B')
    f.resolve(null)
    await done
    expect(s.model.text(s.t)).toBe('a.php edited B')
    expect(s.t).toMatchObject({ dirty: true, mtime: 8 })
    expect(s.model.toast).toHaveBeenCalledOnce()
  })
  it('hasil formatter masuk bila isinya tidak berubah', async () => {
    editorSettings.formatOnSave = true
    const s = setup(makeTab('a.php'))
    api.phpFormatter.mockResolvedValue('Laravel Pint')
    api.readFile.mockResolvedValue({ text: 'formatted', mtime: 8 })
    await s.save.save(s.t)
    expect(s.model.text(s.t)).toBe('formatted')
    expect(s.t).toMatchObject({ dirty: false, mtime: 8 })
  })
  it('format dari language server dilewati bila isi berubah selama menunggu', async () => {
    editorSettings.formatOnSave = true
    const s = setup(makeTab('a.ts'))
    const r = deferred<unknown[]>()
    lsp.capabilities.mockReturnValue({ documentFormattingProvider: true })
    lsp.lspRequest.mockReturnValue(r.promise)
    const done = s.save.save(s.t)
    await settle()
    s.model.type(s.t, ' B')
    r.resolve([{ range: {}, newText: '' }])
    await done
    expect(s.files.editTab).not.toHaveBeenCalled()
    expect(written(0)).toBe('a.ts edited B')
    expect(s.t.dirty).toBe(false)
  })
})

describe('menutup tab', () => {
  it('Save lalu mengetik: ditanya lagi, bukan langsung ditutup', async () => {
    const s = setup(makeTab('a'))
    const w = deferred<number>()
    api.writeFile.mockReturnValueOnce(w.promise)
    const closed = s.editor.closeTab(0, 0)
    await settle()
    s.editor.answer('save')
    await settle()
    s.model.type(s.t, ' B')
    w.resolve(5)
    await settle()
    expect(s.model.allTabs.value).toHaveLength(1)
    expect(s.editor.asking.value).not.toBeNull()
    s.editor.answer('save')
    await closed
    expect(written(1)).toBe('a edited B')
    expect(s.model.allTabs.value).toHaveLength(0)
  })
  it('selama save berjalan: menunggu, lalu menutup tanpa bertanya', async () => {
    const s = setup(makeTab('a'))
    const w = deferred<number>()
    api.writeFile.mockReturnValueOnce(w.promise)
    void s.save.save(s.t)
    await settle()
    const closed = Promise.all([s.editor.closeTab(0, 0), s.editor.closeTab(0, 0)])
    await settle()
    expect(s.editor.asking.value).toBeNull()
    w.resolve(5)
    await closed
    expect(s.model.allTabs.value).toHaveLength(0)
  })
})

describe('cadangan', () => {
  it('tulis yang masih berjalan selesai dulu sebelum dihapus', async () => {
    const s = setup(makeTab('a'))
    const put = deferred<null>()
    api.backupPut.mockReturnValueOnce(put.promise)
    const backing = s.session.writeBackups()
    await settle()
    await s.save.save(s.t)
    await settle()
    expect(s.drops()).toBe(0)
    put.resolve(null)
    await backing
    await settle()
    expect(s.drops()).toBe(1)
  })
  it('memuat ulang dari disk dibatalkan bila pengguna mulai mengetik', async () => {
    const s = setup(makeTab('a', { dirty: false }))
    s.model.replaceDoc(s.t, 'a')
    const r = deferred<unknown>()
    api.statFile.mockResolvedValue(9)
    api.readFile.mockReturnValue(r.promise)
    const done = s.save.onDiskChange(['/p/a'])
    await settle()
    s.model.type(s.t, ' typed')
    r.resolve({ text: 'from disk', mtime: 9, eol: '\n', bom: false })
    await done
    expect(s.model.text(s.t)).toBe('a typed')
    expect(s.t.banner?.kind).toBe('changed')
  })
})
