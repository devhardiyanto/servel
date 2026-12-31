import { describe, expect, it } from 'vitest'
import type { WsFolder } from '@/editor/api'
import type { Project, ProjectGroup } from '@/types/mise'
import { isSingle, planImport, projectKeys, resolveRows, rowOf, stayingIn, usable, type Detected, type ImportFile, type ImportRow } from './workspaceImport'

const folder = (name: string, over: Partial<WsFolder> = {}): WsFolder => ({ name, path: `C:\\dev\\acme\\${name}`, written: `source-code/${name}`, exists: true, unsupported: null, ...over })
const laravel: Detected = { name: 'acme-api', port: 8000, kind: 'Laravel', command: 'php artisan serve' }
const none: Detected = { name: 'acme', port: 3000, kind: '', command: '' }
const file: ImportFile = { name: 'acme', source: 'C:\\dev\\acme\\acme.code-workspace', groupId: null, staying: [], known: '' }
const project = (id: string, path: string, groupId: string | null = null): Project => ({ id, name: id, path, groupId })
/** Config tidak berubah sejak pratinjau. */
const seen = (f: ImportFile, projects: Project[]): ImportFile => ({ ...f, known: projectKeys(projects) })
const plan = (rows: ImportRow[], f: ImportFile, projects: Project[], groups: ProjectGroup[], newId: () => string) => { const r = planImport(rows, seen(f, projects), projects, groups, newId); if (!r) throw new Error('pratinjau dianggap usang'); return r }
const ids = () => { let n = 0; return () => `new${++n}` }

describe('baris import (W2)', () => {
  const groups: ProjectGroup[] = [{ id: 'g1', name: 'Work' }]
  const row = (f: WsFolder, d: Detected | null = null, projects: Project[] = []) => rowOf(f, d, projects, groups, null)
  it('membedakan project, folder biasa, dan yang dilewati', () => {
    expect(row(folder('acme-api'), laravel).state).toBe('new')
    expect(row(folder('docs'), none).state).toBe('editor')
    expect(row(folder('gone', { exists: false })).state).toBe('missing')
    expect(row(folder('infra', { unsupported: 'WSL folders are not supported yet' })).state).toBe('unsupported')
  })
  it('folder yang sudah ada ditautkan, dan perpindahan dari grup lain disebut', () => {
    const r = row(folder('acme-api'), laravel, [project('api', 'C:/dev/acme/acme-api/', 'g1')])
    expect(r).toMatchObject({ state: 'link', movesFrom: 'Work' })
    expect(rowOf(folder('acme-api'), null, [project('api', 'C:\\dev\\acme\\acme-api', 'g1')], groups, 'g1').movesFrom).toBe('')
  })
})

describe('perubahan config', () => {
  const old = [project('other', 'C:\\dev\\other'), project('api', 'C:\\dev\\acme\\acme-api')]
  const rows = (projects: Project[]) => [
    rowOf(folder('acme'), none, projects, [], null),
    rowOf(folder('acme-web'), { ...laravel, name: 'acme-web', port: 3000 }, projects, [], null),
    rowOf(folder('acme-api'), null, projects, [], null),
    rowOf(folder('gone', { exists: false }), null, projects, [], null),
  ]
  it('membuat satu grup berurutan seperti file, tanpa menggandakan project', () => {
    const p = plan(rows(old), file, old, [], ids())
    expect(p.groups).toEqual([{ id: 'new1', name: 'acme', collapsed: false, source: file.source, editorFolders: ['C:\\dev\\acme\\acme'] }])
    expect(p.projects.map((x) => [x.id, x.groupId ?? null])).toEqual([['other', null], ['new2', 'new1'], ['api', 'new1']])
    expect(p.projects[1]).toMatchObject({ name: 'acme-web', port: 3000, command: 'php artisan serve', kind: 'Laravel' })
    expect(p.groupId).toBe('new1')
  })
  it('import ulang memperbarui grup yang sama, termasuk nama yang sudah diubah', () => {
    const groups: ProjectGroup[] = [{ id: 'g', name: 'My acme', collapsed: true, source: file.source.replace(/\\/g, '/'), editorFolders: ['C:\\old'] }]
    const p = plan(rows(old), { ...file, groupId: 'g' }, old, groups, ids())
    expect(p.groups).toEqual([{ id: 'g', name: 'My acme', collapsed: true, source: file.source, editorFolders: ['C:\\dev\\acme\\acme'] }])
  })
  it('satu folder: setting ditautkan ke project, tanpa grup (W9)', () => {
    const one = plan([rows(old)[2]], file, old, [], ids())
    expect(one).toMatchObject({ groups: [], groupId: null, projectId: 'api' })
    expect(one.projects[1]).toEqual({ ...old[1], workspaceFile: file.source })
    const fresh = plan([rowOf(folder('acme-web'), laravel, [], [], null)], file, [], [], ids())
    expect(fresh.projects).toMatchObject([{ id: 'new1', workspaceFile: file.source }])
    expect(fresh.projects[0].groupId).toBeUndefined()
  })
  it('satu folder yang bukan project tidak mengubah config', () => {
    const p = plan([rows(old)[0]], file, old, [], ids())
    expect(p).toEqual({ projects: old, groups: [], groupId: null, projectId: null })
    expect(usable(rows(old)[0])).toBe(true)
  })
})

describe('config berubah selagi pratinjau terbuka (CR-148-01)', () => {
  const api = project('api', 'C:\\dev\\acme\\acme-api')
  const web = rowOf(folder('acme-web'), { ...laravel, name: 'acme-web', port: 3000 }, [], [], null)
  const preview = [rowOf(folder('acme-api'), null, [{ ...api, port: 8000 }], [], null), web]
  it('memakai isi project terbaru, bukan salinan di pratinjau', () => {
    const now = [{ ...api, port: 9000, name: 'API v2' }]
    expect(plan(preview, file, now, [], ids()).projects[0]).toMatchObject({ id: 'api', port: 9000, name: 'API v2' })
    expect(plan([preview[0]], file, now, [], ids()).projects).toEqual([{ ...now[0], workspaceFile: file.source }])
  })
  it('meminta konfirmasi ulang bila keputusannya berubah', () => {
    const groups: ProjectGroup[] = [{ id: 'g', name: 'acme', source: file.source }, { id: 'w', name: 'Work' }]
    expect(planImport(preview, seen(file, []), [], [], ids()), 'project dihapus').toBeNull()
    expect(planImport([preview[0]], seen(file, []), [], [], ids()), 'satu folder').toBeNull()
    expect(planImport(preview, seen(file, [{ ...api, groupId: 'w' }]), [{ ...api, groupId: 'w' }], [groups[1]], ids()), 'masuk grup lain').toBeNull()
    expect(planImport(preview, seen(file, [api, project('web', 'C:\\dev\\acme\\acme-web')]), [api, project('web', 'C:\\dev\\acme\\acme-web')], [], ids()), 'sudah ditambahkan').toBeNull()
    expect(planImport(preview, seen(file, [api]), [api], [groups[0]], ids()), 'grupnya sudah ada').toBeNull()
    expect(planImport(preview, seen(file, [api, { ...project('x', 'C:\\dev\\x'), port: 3000 }]), [api, { ...project('x', 'C:\\dev\\x'), port: 3000 }], [], ids()), 'port dipakai').toBeNull()
  })
  it('project berubah sejak path sebenarnya diperiksa (CR-148-07)', () => {
    const alias = project('alias', 'C:\\link')
    expect(planImport(preview, seen(file, [api]), [api, alias], [], ids())).toBeNull()
    expect(planImport(preview, seen(file, [api]), [{ ...api, port: 9000 }], [], ids()), 'hanya isi yang berubah').not.toBeNull()
  })
  it('anggota yang tidak ada di file tetap tinggal dan disebut', () => {
    const groups: ProjectGroup[] = [{ id: 'g', name: 'acme', source: file.source }]
    const now = [{ ...api, groupId: 'g' }, project('old', 'C:\\dev\\old', 'g')]
    const r = resolveRows(preview, file.source, now, groups)
    const staying = stayingIn('g', r, now).map((p) => p.id)
    expect(staying).toEqual(['old'])
    expect(plan(r, { ...file, groupId: 'g', staying }, now, groups, ids()).projects.filter((p) => p.groupId === 'g')).toHaveLength(3)
    expect(planImport(r, seen({ ...file, groupId: 'g', staying: [] }, now), now, groups, ids())).toBeNull()
  })
})

describe('folder yang sama ditulis dua kali (CR-148-02)', () => {
  const twice = (projects: Project[]) => resolveRows([rowOf(folder('api'), laravel, projects, [], null), rowOf(folder('api', { written: './api', name: 'API lagi' }), laravel, projects, [], null)], file.source, projects, [])
  it('hanya baris pertama yang dipakai, dan sisanya satu folder', () => {
    const rows = twice([])
    expect(rows.map((r) => r.state)).toEqual(['new', 'duplicate'])
    expect(isSingle(rows)).toBe(true)
    expect(plan(rows, file, [], [], ids())).toMatchObject({ groups: [], projects: [{ id: 'new1' }] })
  })
  it('project yang sudah ada tidak menjadi dua anggota dengan id yang sama', () => {
    const now = [project('api', 'C:\\dev\\acme\\api')]
    const rows = resolveRows([...twice(now), rowOf(folder('docs'), none, now, [], null)], file.source, now, [])
    expect(rows.map((r) => r.state)).toEqual(['link', 'duplicate', 'editor'])
    expect(plan(rows, file, now, [], ids()).projects.map((p) => p.id)).toEqual(['api'])
  })
  it('baris ganda yang belum ditandai tidak pernah ditulis', () => {
    const r = rowOf(folder('api'), laravel, [], [], null)
    expect(planImport([r, { ...r }], seen(file, []), [], [], ids())).toBeNull()
  })
})
