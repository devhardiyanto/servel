import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import type { Project } from '@/types/mise'
import { useConfig } from './useConfig'
import { useToast } from './useToast'
import { useWorkspaceImport } from './useWorkspaceImport'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => undefined), emit: vi.fn() }))
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }))

// Path sebenarnya tiruan: `alias` adalah symlink ke `api`. Perilaku `editor_real_paths`
// dengan symlink sungguhan diuji di `editor/tests.rs`.
vi.stubGlobal('window', globalThis)
const at = (n: string) => `/home/dev/acme/${n}`
const disk: Record<string, string> = { [at('api')]: at('api'), [at('web')]: at('web'), [at('alias')]: at('api') }
let writes: { projects: Project[] }[] = []
let hooks: Record<string, () => unknown> = {}
let folders: string[] = []
const detection = (path: string, taken: number[]) => {
  let port = 8000
  while (taken.includes(port)) port++
  return { name: path.split('/').pop(), port, detection: { label: 'Laravel', command: 'php artisan serve' } }
}

beforeEach(async () => {
  disk[at('alias')] = at('api')
  writes = []
  hooks = {}
  folders = ['api', 'web']
  vi.mocked(invoke).mockImplementation((async (cmd: string, a: Record<string, unknown> = {}) => {
    await hooks[cmd]?.()
    if (cmd === 'config_read') return { version: 7, projects: [], profiles: [], groups: [] }
    if (cmd === 'config_write') { writes.push(JSON.parse(JSON.stringify(a.config))); return undefined }
    if (cmd === 'editor_real_paths') return (a.paths as string[]).map((p) => disk[p] ?? null)
    if (cmd === 'project_detect') return detection(a.path as string, a.taken as number[])
    if (cmd === 'editor_read_code_workspace') return { name: 'acme', ignored: [], folders: folders.map((n) => ({ name: n, path: at(n), written: n, exists: true, unsupported: null })) }
    if (cmd === 'editor_code_workspace_settings') return { sources: [], used: [], notUsed: [], overrides: {} }
    return []
  }) as never)
  await useConfig().load()
})
afterEach(() => { useWorkspaceImport().preview.value = null; useWorkspaceImport().importError.value = null })

const source = () => at('acme.code-workspace')
const add = (id: string, path: string, port: number) => useConfig().changeProjects((projects, groups) => ({ projects: [...projects, { id, name: id, path, port }], groups }))
const projects = () => useConfig().config.value.projects
const states = () => useWorkspaceImport().preview.value?.rows.map((r) => [r.name, r.state, r.project?.id ?? null])

describe('CR-148-07: project lewat symlink ditambahkan selagi pratinjau terbuka', () => {
  it('tidak menjadi dua project; tabel menunjukkan project yang sudah ada', async () => {
    const w = useWorkspaceImport()
    await w.read(source())
    expect(states()).toEqual([['api', 'new', null], ['web', 'new', null]])
    await add('mine', at('alias'), 9000)
    writes = []
    await w.confirm()
    expect(writes).toHaveLength(0)
    expect(w.preview.value?.changed).toBe(true)
    expect(states()).toEqual([['api', 'link', 'mine'], ['web', 'new', null]])
    await w.confirm()
    expect(projects().map((p) => [p.path, p.port])).toEqual([[at('alias'), 9000], [at('web'), 8000]])
    expect(w.preview.value).toBeNull()
  })
  it('juga bila ditambahkan di antara pemeriksaan ulang dan penulisan', async () => {
    const w = useWorkspaceImport()
    folders = ['api']
    await w.read(source())
    let once = false
    hooks.project_detect = async () => { if (!once) { once = true; await add('mine', at('alias'), 9000) } }
    await w.confirm()
    expect(projects().map((p) => p.id)).toEqual(['mine'])
    expect(states()).toEqual([['api', 'link', 'mine']])
    await w.confirm()
    expect(projects()).toEqual([{ id: 'mine', name: 'mine', path: at('alias'), port: 9000, workspaceFile: source() }])
  })
  it('project lain yang tidak ada hubungannya tidak meminta konfirmasi ulang, dan port tidak bentrok', async () => {
    const w = useWorkspaceImport()
    await w.read(source())
    await add('other', '/home/dev/other', 8000)
    await w.confirm()
    expect(w.preview.value).toBeNull()
    expect(projects().map((p) => p.port)).toEqual([8000, 8001, 8002])
  })
  it('CR-148-11: symlink milik project berpindah target sesudah pratinjau', async () => {
    const w = useWorkspaceImport()
    await add('mine', at('alias'), 9000)
    await w.read(source())
    expect(states()).toEqual([['api', 'link', 'mine'], ['web', 'new', null]])
    writes = []
    disk[at('alias')] = at('other')
    await w.confirm()
    expect(writes).toHaveLength(0)
    expect(w.preview.value?.changed).toBe(true)
    expect(w.preview.value?.rows.map((r) => [r.path, r.state])).toEqual([[at('api'), 'new'], [at('web'), 'new']])
    // Kembali ke target semula: project yang sama dikenali lagi.
    disk[at('alias')] = at('api')
    await w.confirm()
    expect(states()?.[0]).toEqual(['api', 'link', 'mine'])
    disk[at('alias')] = at('other')
    await w.confirm(); await w.confirm()
    expect(projects().map((p) => [p.path, !!p.groupId])).toEqual([[at('alias'), false], [at('api'), true], [at('web'), true]])
  })
  it('path yang tidak bisa diperiksa menghentikan import, bukan memakai path mentah', async () => {
    const w = useWorkspaceImport()
    await w.read(source())
    writes = []
    hooks.editor_real_paths = () => { throw new Error('denied') }
    const error = vi.spyOn(useToast(), 'error')
    await w.confirm()
    expect(writes).toHaveLength(0)
    expect(projects()).toEqual([])
    error.mockRestore()
    await w.read(source())
    expect(w.importError.value).toMatchObject({ title: 'The folders could not be checked', line: null })
  })
})
