// Import `.code-workspace` (canvas W2, W9): baris tabel dan perubahan config yang
// dihasilkannya. Fungsi murni; dialog dan pembacaan file ada di useWorkspaceImport.
import type { WsFolder } from '@/editor/api'
import type { Project, ProjectGroup } from '@/types/mise'
import { groupNameOf } from './projectGroups'
import { samePath } from './paths'

export interface Detected { name: string; port: number; kind: string; command: string }

/**
 * - `link`: sudah menjadi project Kova.
 * - `new`: jenisnya dikenali, jadi project baru.
 * - `editor`: jenisnya tidak dikenali, hanya dibuka di Kova Editor.
 * - `missing`, `unsupported`: dilewati.
 */
export type RowState = 'link' | 'new' | 'editor' | 'missing' | 'unsupported'
export interface ImportRow {
  name: string
  path: string
  written: string
  state: RowState
  detected: Detected | null
  project: Project | null
  /** Grup lain yang ditinggalkan project ini. */
  movesFrom: string
}

export function rowOf(f: WsFolder, detected: Detected | null, projects: Project[], groups: ProjectGroup[], targetGroup: string | null): ImportRow {
  const project = projects.find((p) => samePath(p.path, f.path)) ?? null
  const base = { name: f.name, path: f.path, written: f.written || f.path, detected, project: null, movesFrom: '' }
  if (f.unsupported) return { ...base, state: 'unsupported' }
  if (!f.exists) return { ...base, state: 'missing' }
  if (project) return { ...base, state: 'link', project, movesFrom: project.groupId === targetGroup ? '' : groupNameOf(project, groups) }
  return { ...base, state: detected?.command ? 'new' : 'editor' }
}

export const usable = (r: ImportRow): boolean => r.state === 'link' || r.state === 'new' || r.state === 'editor'

/** Grup yang sudah berasal dari file ini; import ulang memperbaruinya. */
export function groupFrom(source: string, groups: ProjectGroup[]): ProjectGroup | null {
  return groups.find((g) => !!g.source && samePath(g.source, source)) ?? null
}

/** Hanya satu folder di file: tetap project tunggal, tanpa grup (W9). */
export const isSingle = (rows: ImportRow[]): boolean => rows.length === 1

export interface ImportPlan { projects: Project[]; groups: ProjectGroup[]; groupId: string | null; projectId: string | null }

/** Config baru setelah import. Baris yang tidak bisa dipakai dilewati. */
export function planImport(rows: ImportRow[], file: { name: string; source: string }, projects: Project[], groups: ProjectGroup[], newId: () => string): ImportPlan {
  const list = rows.filter(usable)
  const create = (r: ImportRow): Project => ({ id: newId(), name: r.detected?.name || r.name, path: r.path, kind: r.detected?.kind, command: r.detected?.command, port: r.detected?.port })
  if (isSingle(rows)) {
    const r = list[0]
    if (!r || r.state === 'editor') return { projects, groups, groupId: null, projectId: null }
    const p = { ...(r.project ?? create(r)), workspaceFile: file.source }
    return { projects: r.project ? projects.map((x) => (x.id === p.id ? p : x)) : [...projects, p], groups, groupId: null, projectId: p.id }
  }
  const old = groupFrom(file.source, groups)
  const group: ProjectGroup = {
    ...(old ?? { id: newId(), name: file.name, collapsed: false }), source: file.source,
    editorFolders: list.filter((r) => r.state === 'editor').map((r) => r.path),
  }
  // Urutan anggota mengikuti urutan di file.
  const members = list.filter((r) => r.state !== 'editor').map((r) => ({ ...(r.project ?? create(r)), groupId: group.id }))
  const ids = new Set(members.map((m) => m.id))
  return {
    projects: [...projects.filter((p) => !ids.has(p.id)), ...members],
    groups: old ? groups.map((g) => (g.id === old.id ? group : g)) : [...groups, group],
    groupId: group.id, projectId: null,
  }
}
