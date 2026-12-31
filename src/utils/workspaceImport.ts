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
 * - `duplicate`: folder yang sama sudah ada di baris sebelumnya.
 */
export type RowState = 'link' | 'new' | 'editor' | 'missing' | 'unsupported' | 'duplicate'
export interface ImportRow {
  name: string
  /** Yang dipakai dan ditampilkan; ejaan path milik project bila sudah ada di Kova. */
  path: string
  /** Folder yang diminta file. Pemeriksaan ulang selalu mulai dari sini, bukan dari `path`. */
  asked: string
  written: string
  state: RowState
  detected: Detected | null
  project: Project | null
  /** Grup lain yang ditinggalkan project ini. */
  movesFrom: string
}

export function rowOf(f: WsFolder, detected: Detected | null, projects: Project[], groups: ProjectGroup[], targetGroup: string | null): ImportRow {
  const project = projects.find((p) => samePath(p.path, f.path)) ?? null
  const base = { name: f.name, path: f.path, asked: f.path, written: f.written || f.path, detected, project: null, movesFrom: '' }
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

/** Folder yang ditulis dua kali hanya dipakai sekali: id dan path project tetap unik. */
export function dedupe(rows: ImportRow[]): ImportRow[] {
  return rows.map((r, i) => (usable(r) && rows.slice(0, i).some((x) => usable(x) && samePath(x.path, r.path)) ? { ...r, state: 'duplicate', project: null, movesFrom: '' } : r))
}

/** Hanya satu folder di file: tetap project tunggal, tanpa grup (W9). Folder ganda tidak dihitung. */
export const isSingle = (rows: ImportRow[]): boolean => rows.filter((r) => r.state !== 'duplicate').length === 1

/** File yang diimpor. `groupId`: grup yang akan diperbarui menurut pratinjau. */
export interface ImportFile { name: string; source: string; groupId: string | null; /** Id anggota grup yang tetap tinggal. */ staying: string[]; /** `projectKeys` saat path sebenarnya diperiksa. */ known: string }

/** Project dan foldernya. Selama ini sama, hasil pemeriksaan path sebenarnya (symlink) masih berlaku. */
export const projectKeys = (projects: Project[]): string => JSON.stringify(projects.map((p) => [p.id, p.path]).sort())

/** Folder seperti diminta file, untuk diperiksa lagi. */
export const folderOf = (r: ImportRow): WsFolder => ({
  name: r.name, path: r.asked, written: r.written, exists: r.state !== 'missing', unsupported: r.state === 'unsupported' ? r.state : null,
})

/** Baris yang sama menurut config sekarang. */
export function resolveRows(rows: ImportRow[], source: string, projects: Project[], groups: ProjectGroup[]): ImportRow[] {
  const target = groupFrom(source, groups)?.id ?? null
  return dedupe(rows.map((r) => ({ ...rowOf({ ...folderOf(r), path: r.path }, r.detected, projects, groups, target), asked: r.asked })))
}

/** Yang dilihat dan diputuskan pengguna di pratinjau: bila berbeda, pratinjau harus dilihat lagi. */
export const decisions = (rows: ImportRow[], groupId: string | null, staying: string[]): string =>
  JSON.stringify([groupId, staying, rows.map((r) => [r.path, r.state, r.project?.id ?? null, r.movesFrom, r.state === 'new' ? r.detected?.command : null])])

/** Anggota grup yang tidak ada di file. Import tidak mengeluarkannya. */
export function stayingIn(groupId: string | null, rows: ImportRow[], projects: Project[]): Project[] {
  return groupId ? projects.filter((p) => p.groupId === groupId && !rows.some((r) => r.project?.id === p.id)) : []
}

export interface ImportPlan { projects: Project[]; groups: ProjectGroup[]; groupId: string | null; projectId: string | null }

/**
 * Config baru setelah import. Selalu dihitung dari `projects` dan `groups` yang
 * terbaru, bukan dari salinan di `preview`. `null`: config berubah sejak pratinjau
 * dibuat sehingga hasilnya akan berbeda dari yang dilihat pengguna.
 */
export function planImport(preview: ImportRow[], file: ImportFile, projects: Project[], groups: ProjectGroup[], newId: () => string): ImportPlan | null {
  // `samePath` tidak mengenali symlink. Project yang berubah sejak pemeriksaan harus diperiksa lagi.
  if (projectKeys(projects) !== file.known) return null
  const rows = resolveRows(preview, file.source, projects, groups)
  const old = groupFrom(file.source, groups)
  const staying = stayingIn(old?.id ?? null, rows, projects).map((p) => p.id)
  if (decisions(preview, file.groupId, file.staying) !== decisions(rows, old?.id ?? null, staying)) return null
  const list = rows.filter(usable)
  const ports = new Set(projects.map((p) => p.port).filter(Boolean))
  if (list.some((r) => r.state === 'new' && ports.has(r.detected?.port))) return null
  const create = (r: ImportRow): Project => ({ id: newId(), name: r.detected?.name || r.name, path: r.path, kind: r.detected?.kind, command: r.detected?.command, port: r.detected?.port })
  if (isSingle(rows)) {
    const r = list[0]
    if (!r || r.state === 'editor') return { projects, groups, groupId: null, projectId: null }
    const p = { ...(r.project ?? create(r)), workspaceFile: file.source }
    return { projects: r.project ? projects.map((x) => (x.id === p.id ? p : x)) : [...projects, p], groups, groupId: null, projectId: p.id }
  }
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
