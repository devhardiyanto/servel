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

describe('keadaan berubah selama menutup (review PR #146, putaran 2)', () => {
  /** Isi folder cadangan. Nama filenya tidak membedakan huruf besar hanya untuk path Windows, lihat backup.rs. */
  const nameOf = (path: string) => (path.includes('\\') ? path.toLowerCase() : path)
  let disk: Map<string, { path: string; text: string }>
  beforeEach(async () => {
    disk = new Map()
    api.backupPut.mockImplementation(async (b: { path: string; text: string }) => { disk.set(nameOf(b.path), b); return null })
    api.backupDrop.mockImplementation(async (path: string) => { disk.delete(nameOf(path)); return null })
    api.statFile.mockResolvedValue(1)
  })
  const saved = () => [...disk.values()].map((b) => [b.path, b.text])
  /** Mulai menutup, dan tahan penulisan cadangan pertama sampai `release`. */
  async function closing(...tabs: Tab[]) {
    const s = setup(...tabs)
    const close = useEditorClose(s.model as never, s.session, s.save)
    const gate = deferred<null>()
    const put = api.backupPut.getMockImplementation()!
    api.backupPut.mockImplementationOnce(async (b) => { await gate.promise; return put(b) })
    const may = close.mayClose()
    await settle()
    return { ...s, close, may, release: () => gate.resolve(null) }
  }
  it('CR-146-07: rename saat cadangan ditulis: cadangan pindah ke path baru', async () => {
    const s = await closing(makeTab('a'))
    void s.save.onMoved('/p/a', '/p/b')
    s.release()
    expect(await s.may).toBe(true)
    expect(saved()).toEqual([['/p/b', 'a edited']])
  })
  it('CR-146-07: cadangan lama tidak dihapus bila yang baru gagal ditulis', async () => {
    const s = await closing(makeTab('a'))
    api.backupPut.mockRejectedValue('disk full')
    void s.save.onMoved('/p/a', '/p/b')
    s.release()
    await settle()
    expect(s.close.problem.value).toMatchObject({ files: ['b'] })
    expect(saved()).toEqual([['/p/a', 'a edited']])
    s.close.choose('cancel')
    expect(await s.may).toBe(false)
  })
  it('rename folder: semua tab langsung pindah, tanpa menunggu tab sebelumnya', async () => {
    const s = await closing(makeTab('d/a'), makeTab('d/b'))
    lang.load = () => new Promise(() => {})
    void s.save.onMoved('/p/d', '/p/e')
    s.release()
    expect(await s.may).toBe(true)
    expect(saved().map((x) => x[0]).sort()).toEqual(['/p/e/a', '/p/e/b'])
  })
  it('rename yang hanya mengubah huruf besar tidak menghapus cadangannya', async () => {
    for (const [from, to] of [['C:\\p\\a', 'C:\\p\\A'], ['/p/a', '/p/A']]) {
      disk.clear()
      const s = await closing(makeTab('a', { path: from }))
      void s.save.onMoved(from, to)
      s.release()
      expect(await s.may).toBe(true)
      expect(saved()).toEqual([[to, 'a edited']])
    }
  })
  it('CR-146-08: undo sampai bersih saat menutup membuang cadangan usang', async () => {
    const s = await closing(makeTab('a'))
    s.model.replaceDoc(s.t, 'a')
    s.t.dirty = false
    s.release()
    expect(await s.may).toBe(true)
    expect(saved()).toEqual([])
  })
  it('CR-146-08: undo sampai bersih tanpa menutup juga membuangnya', async () => {
    const s = setup(makeTab('a'))
    await s.session.writeBackups()
    s.model.replaceDoc(s.t, 'a')
    s.t.dirty = false
    await s.session.writeBackups()
    expect(saved()).toEqual([])
  })
  it('tab yang dibuang selama antre tidak dicadangkan lagi', async () => {
    const s = await closing(makeTab('a'), makeTab('b', { dirty: false }))
    void s.session.writeBackups()
    const shut = s.editor.closeTab(0, 0)
    await settle()
    s.editor.answer('discard')
    await shut
    s.release()
    expect(await s.may).toBe(true)
    expect(saved()).toEqual([])
  })
  it('CR-146-09: stat dari rename lama tidak menimpa mtime', async () => {
    const s = setup(makeTab('a'))
    const [b, c] = [deferred<number>(), deferred<number>()]
    api.statFile.mockReturnValueOnce(b.promise).mockReturnValueOnce(c.promise)
    const first = s.save.onMoved('/p/a', '/p/b')
    await settle()
    const second = s.save.onMoved('/p/b', '/p/c')
    await settle()
    c.resolve(1)
    await second
    b.resolve(77)
    await first
    expect(s.t).toMatchObject({ path: '/p/c', mtime: 1 })
  })
  it('CR-146-09: kembali ke path yang sama memakai stat terakhir', async () => {
    const s = setup(makeTab('a'))
    const old = deferred<number>()
    api.statFile.mockReturnValueOnce(old.promise).mockResolvedValue(1)
    const first = s.save.onMoved('/p/a', '/p/b')
    await settle()
    await s.save.onMoved('/p/b', '/p/c')
    await s.save.onMoved('/p/c', '/p/b')
    old.resolve(77)
    await first
    expect(s.t).toMatchObject({ path: '/p/b', mtime: 1 })
  })
  it('CR-146-11: dua file yang hanya beda huruf besar punya cadangan sendiri', async () => {
    const s = await closing(makeTab('notes.ts'), makeTab('Notes.ts'))
    s.release()
    expect(await s.may).toBe(true)
    expect(saved().sort()).toEqual([['/p/Notes.ts', 'Notes.ts edited'], ['/p/notes.ts', 'notes.ts edited']])
    // Yang satu di-undo: cadangan yang lain tetap ada.
    s.model.replaceDoc(s.t, 'notes.ts')
    s.t.dirty = false
    expect(await s.close.mayClose()).toBe(true)
    expect(saved()).toEqual([['/p/Notes.ts', 'Notes.ts edited']])
  })
  it('CR-146-12: cadangan usang yang gagal dihapus ditanyakan, bukan ditelan', async () => {
    const s = setup(makeTab('a'))
    const close = useEditorClose(s.model as never, s.session, s.save)
    await s.session.writeBackups()
    s.model.replaceDoc(s.t, 'a')
    s.t.dirty = false
    const drop = api.backupDrop.getMockImplementation()!
    api.backupDrop.mockRejectedValue('denied')
    const may = close.mayClose()
    await settle()
    expect(close.problem.value).toMatchObject({ files: ['a'], reason: 'denied', stale: true })
    close.choose('cancel')
    expect(await may).toBe(false)
    const again = close.mayClose()
    await settle()
    api.backupDrop.mockImplementation(drop)
    close.choose('retry')
    expect(await again).toBe(true)
    expect(saved()).toEqual([])
  })
  it('CR-146-12: hapus yang gagal setelah Save diulang saat menutup', async () => {
    const s = setup(makeTab('a'))
    await s.session.writeBackups()
    api.backupDrop.mockRejectedValueOnce('locked')
    await s.save.save(s.t)
    await settle()
    expect(saved()).toHaveLength(1)
    expect(await useEditorClose(s.model as never, s.session, s.save).mayClose()).toBe(true)
    expect(saved()).toEqual([])
  })
  it('CR-146-13: menutup menunggu cadangan berkala yang masih berjalan', async () => {
    const s = setup(makeTab('a'))
    const gate = deferred<null>()
    const put = api.backupPut.getMockImplementation()!
    api.backupPut.mockImplementationOnce(async (b) => { await gate.promise; return put(b) })
    void s.session.writeBackups()
    await settle()
    s.model.replaceDoc(s.t, 'a')
    s.t.dirty = false
    let closed = false
    const may = useEditorClose(s.model as never, s.session, s.save).mayClose().then((ok) => { closed = ok; return ok })
    await settle()
    expect(closed).toBe(false)
    gate.resolve(null)
    expect(await may).toBe(true)
    expect(saved()).toEqual([])
  })
  it('CR-146-13: menutup menunggu penghapusan cadangan yang masih berjalan', async () => {
    const s = setup(makeTab('a'))
    await s.session.writeBackups()
    const gate = deferred<null>()
    const drop = api.backupDrop.getMockImplementation()!
    api.backupDrop.mockImplementationOnce(async (p) => { await gate.promise; return drop(p) })
    await s.save.save(s.t)
    let closed = false
    const may = useEditorClose(s.model as never, s.session, s.save).mayClose().then((ok) => { closed = ok; return ok })
    await settle()
    expect(closed).toBe(false)
    gate.resolve(null)
    expect(await may).toBe(true)
    expect(saved()).toEqual([])
  })
})
