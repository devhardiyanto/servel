import { describe, expect, it } from 'vitest'
import type { WsFolder } from '@/editor/api'
import type { Project, ProjectGroup } from '@/types/mise'
import { planImport, rowOf, usable, type Detected } from './workspaceImport'

const folder = (name: string, over: Partial<WsFolder> = {}): WsFolder => ({ name, path: `C:\\dev\\acme\\${name}`, written: `source-code/${name}`, exists: true, unsupported: null, ...over })
const laravel: Detected = { name: 'acme-api', port: 8000, kind: 'Laravel', command: 'php artisan serve' }
const none: Detected = { name: 'acme', port: 3000, kind: '', command: '' }
const file = { name: 'acme', source: 'C:\\dev\\acme\\acme.code-workspace' }
const project = (id: string, path: string, groupId: string | null = null): Project => ({ id, name: id, path, groupId })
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
    const p = planImport(rows(old), file, old, [], ids())
    expect(p.groups).toEqual([{ id: 'new1', name: 'acme', collapsed: false, source: file.source, editorFolders: ['C:\\dev\\acme\\acme'] }])
    expect(p.projects.map((x) => [x.id, x.groupId ?? null])).toEqual([['other', null], ['new2', 'new1'], ['api', 'new1']])
    expect(p.projects[1]).toMatchObject({ name: 'acme-web', port: 3000, command: 'php artisan serve', kind: 'Laravel' })
    expect(p.groupId).toBe('new1')
  })
  it('import ulang memperbarui grup yang sama, termasuk nama yang sudah diubah', () => {
    const groups: ProjectGroup[] = [{ id: 'g', name: 'My acme', collapsed: true, source: file.source.replace(/\\/g, '/'), editorFolders: ['C:\\old'] }]
    const p = planImport(rows(old), file, old, groups, ids())
    expect(p.groups).toEqual([{ id: 'g', name: 'My acme', collapsed: true, source: file.source, editorFolders: ['C:\\dev\\acme\\acme'] }])
  })
  it('satu folder: setting ditautkan ke project, tanpa grup (W9)', () => {
    const one = planImport([rows(old)[2]], file, old, [], ids())
    expect(one).toMatchObject({ groups: [], groupId: null, projectId: 'api' })
    expect(one.projects[1]).toEqual({ ...old[1], workspaceFile: file.source })
    const fresh = planImport([rowOf(folder('acme-web'), laravel, [], [], null)], file, [], [], ids())
    expect(fresh.projects).toMatchObject([{ id: 'new1', workspaceFile: file.source }])
    expect(fresh.projects[0].groupId).toBeUndefined()
  })
  it('satu folder yang bukan project tidak mengubah config', () => {
    const p = planImport([rows(old)[0]], file, old, [], ids())
    expect(p).toEqual({ projects: old, groups: [], groupId: null, projectId: null })
    expect(usable(rows(old)[0])).toBe(true)
  })
})
