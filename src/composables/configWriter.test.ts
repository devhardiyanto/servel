import { describe, expect, it } from 'vitest'
import { createConfigWriter, revertUnchanged } from './configWriter'

interface Cfg { projects: string[]; theme: string; extra?: string }

function deferred() {
  let resolve: () => void = () => {}
  let reject: (e: unknown) => void = () => {}
  const promise = new Promise<void>((res, rej) => ((resolve = res), (reject = rej)))
  return { promise, resolve, reject }
}

function setup(initial: Cfg) {
  let mem: Cfg = initial
  const writes: Cfg[] = []
  const pending: ReturnType<typeof deferred>[] = []
  const writer = createConfigWriter<Cfg>({
    get: () => mem,
    set: (v) => (mem = v),
    write: (v) => { writes.push(v); const d = deferred(); pending.push(d); return d.promise },
  })
  writer.markSaved(initial)
  return { writer, mem: () => mem, setMem: (v: Cfg) => (mem = v), writes, pending }
}

const tick = () => new Promise((r) => setTimeout(r, 0))

describe('revertUnchanged', () => {
  it('hanya key yang belum diubah lagi yang dikembalikan', () => {
    const r = revertUnchanged<Cfg>({ projects: ['a'], theme: 'light' }, { projects: ['a'], theme: 'dark' }, { projects: [], theme: 'dark', extra: 'x' })
    expect(r).toEqual({ projects: [], theme: 'light', extra: 'x' })
  })
})

describe('createConfigWriter', () => {
  it('CR-01: penulisan A yang gagal tidak menghapus project B yang berhasil, memori sama dengan disk', async () => {
    const t = setup({ projects: [], theme: 'dark' })
    const a = t.writer.commit(() => (t.mem().projects = [...t.mem().projects, 'acme-api'])).catch(() => 'failed')
    const b = t.writer.commit(() => (t.mem().projects = [...t.mem().projects, 'acme-shop']))
    await tick()
    expect(t.writes).toHaveLength(1)
    t.pending[0].reject(new Error('disk full'))
    expect(await a).toBe('failed')
    await tick()
    t.pending[1].resolve()
    await b
    expect(t.mem().projects).toEqual(['acme-shop'])
    expect(t.writes[t.writes.length - 1].projects).toEqual(['acme-shop'])
  })

  it('simpan tertunda yang gagal tidak membuang perubahan yang dibuat sesudahnya', async () => {
    const t = setup({ projects: [], theme: 'dark' })
    t.mem().theme = 'light'
    const errors: unknown[] = []
    const save = t.writer.saveDeferred((e) => errors.push(e))
    await tick()
    t.mem().projects = ['acme-shop']
    t.pending[0].reject(new Error('locked'))
    await save
    expect(errors).toHaveLength(1)
    expect(t.mem()).toEqual({ projects: ['acme-shop'], theme: 'dark' })
  })

  it('flush yang gagal meneruskan error tanpa mengubah memori', async () => {
    const t = setup({ projects: ['acme-shop'], theme: 'dark' })
    const f = t.writer.flush()
    await tick()
    t.pending[0].reject(new Error('denied'))
    await expect(f).rejects.toThrow('denied')
    expect(t.mem().projects).toEqual(['acme-shop'])
  })

  it('tidak menulis lagi setelah commit gagal dikembalikan', async () => {
    const t = setup({ projects: [], theme: 'dark' })
    const errors: unknown[] = []
    const failed = t.writer.commit(() => t.setMem({ ...t.mem(), projects: ['a'] })).catch((e) => e)
    const later = t.writer.saveDeferred((e) => errors.push(e))
    await tick()
    t.pending[0].reject('disk full')
    expect(await failed).toBe('disk full')
    await later
    expect(t.writes).toHaveLength(1)
    expect(errors).toEqual([])
  })
})
