import { beforeEach, describe, expect, it, vi } from 'vitest'

const invoke = vi.hoisted(() => vi.fn())
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }))
import { recentRows, useEditorRecent, type Recent } from './useEditorRecent'

const item = (name: string, over: Partial<Recent> = {}): Recent => ({ key: name, name, folders: [`C:\\dev\\${name}`], workspace: false, exists: true, source: null, ...over })
const acme = item('acme', { folders: ['C:\\dev\\a', 'C:\\dev\\b'], workspace: true, source: 'C:\\dev\\acme.code-workspace' })
const old = item('old-api', { exists: false })

function setup(list: Recent[], picks: (string | null)[]) {
  let rest = list
  invoke.mockImplementation((cmd: string, a: { key: string }) => {
    if (cmd === 'editor_recent') return Promise.resolve(rest)
    if (cmd === 'editor_recent_remove') rest = rest.filter((x) => x.key !== a.key)
    return Promise.resolve(null)
  })
  const model = { roots: { value: ['c:\\dev\\here'] }, toast: vi.fn(), pick: vi.fn(() => { const id = picks.shift(); return Promise.resolve(id ? { id } : null) }) }
  return { model, ...useEditorRecent(model as never) }
}
const called = (cmd: string) => invoke.mock.calls.filter((c) => c[0] === cmd).map((c) => c[1])
beforeEach(() => invoke.mockReset())

describe('Open recent (S3)', () => {
  it('menyebut workspace, folder, dan yang hilang; jendela ini tidak tampil', () => {
    const rows = recentRows([item('here'), acme, item('shop-api'), old], ['c:\\dev\\here'])
    expect(rows.map((r) => [r.label, r.icon, r.detail])).toEqual([
      ['acme', 'layers', 'workspace · 2 folders'],
      ['shop-api', 'folder', 'C:\\dev\\shop-api'],
      ['old-api', 'warning', 'Folder not found · Remove from Recent'],
    ])
  })
  it('workspace dibuka lagi dengan file asalnya', async () => {
    await setup([acme], ['acme']).openRecent()
    expect(called('editor_open_workspace')).toEqual([{ name: 'acme', folders: acme.folders, source: acme.source }])
  })
  it('yang hilang dihapus dari daftar, tidak dibuka, dan daftarnya tampil lagi', async () => {
    const s = setup([old, item('shop-api')], ['old-api', null])
    await s.openRecent()
    expect(called('editor_recent_remove')).toEqual([{ key: 'old-api' }])
    expect(called('editor_open')).toEqual([])
    expect(s.model.pick).toHaveBeenCalledTimes(2)
  })
  it('tanpa riwayat menjelaskan isinya', async () => {
    const s = setup([item('here')], [])
    await s.openRecent()
    expect(s.model.pick).not.toHaveBeenCalled()
    expect(s.model.toast).toHaveBeenCalledOnce()
  })
})
