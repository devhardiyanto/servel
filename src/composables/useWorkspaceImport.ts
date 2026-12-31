// Import `.code-workspace` ke Projects (canvas W2, W3, W9). Kova hanya membaca file
// itu: folder menjadi grup, dan setting-nya dipakai Kova Editor.
import { computed, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { codeWorkspaceSettings, openEditor, openWorkspace, readCodeWorkspace, realPaths, type AppliedSettings, type WsFolder } from '@/editor/api'
import { useConfig } from '@/composables/useConfig'
import { useEditorEntry } from '@/composables/useEditorEntry'
import { useProjectActions } from '@/composables/useProjectActions'
import { useToast } from '@/composables/useToast'
import { samePath } from '@/utils/paths'
import { decisions, dedupe, folderOf, groupFrom, isSingle, planImport, projectKeys, rowOf, stayingIn, usable, type Detected, type ImportPlan, type ImportRow } from '@/utils/workspaceImport'

export interface WorkspacePreview {
  name: string
  source: string
  rows: ImportRow[]
  /** W9/W10: setting di file itu, dipakai dan tidak. */
  applied: AppliedSettings | null
  hasTasks: boolean
  /** Grup yang sudah berasal dari file ini. */
  groupId: string | null
  updates: string
  /** Anggota grup itu yang tidak ada di file. */
  staying: { id: string; name: string }[]
  /** `projectKeys` saat folder diperiksa. */
  known: string
  /** Config berubah selagi pratinjau terbuka, jadi isinya diperbarui. */
  changed: boolean
}

/** W3: file yang gagal dibaca, dengan baris dan kolomnya. */
export interface ImportError {
  title: string
  file: string
  line: number | null
  message: string
  /** [nomor baris, isi] di sekitar error. */
  snippet: [number, string][]
}

const UNREADABLE = 'The file could not be read'

/** Pecah error `jsonc:<baris>:<kolom>:<pesan>\n<n>|<isi>…` dari Rust. */
export function parseImportError(file: string, raw: string): ImportError {
  const [head, ...rest] = raw.split('\n')
  const m = /^jsonc:(\d+):\d+:(.*)$/.exec(head)
  if (!m) return { title: UNREADABLE, file, line: null, message: raw, snippet: [] }
  const snippet = rest
    .map((l) => /^(\d+)\|(.*)$/.exec(l))
    .filter((x): x is RegExpExecArray => !!x)
    .map((x) => [Number(x[1]), x[2]] as [number, string])
  const message = m[2].replace(/^The file could not be read: /, '')
  return { title: UNREADABLE, file, line: Number(m[1]), message: message.charAt(0).toUpperCase() + message.slice(1), snippet }
}

type Found = Pick<WorkspacePreview, 'rows' | 'groupId' | 'updates' | 'staying' | 'known'>
/** Kali Import diulang sendiri bila project lain berubah tetapi isi pratinjau tetap sama. */
const TRIES = 3

const preview = ref<WorkspacePreview | null>(null)
const importError = ref<ImportError | null>(null)
const busy = ref(false)

export function useWorkspaceImport() {
  const { config, changeProjects } = useConfig()
  const toast = useToast()
  const entry = useEditorEntry()
  const actions = useProjectActions()

  async function detect(path: string, taken: number[]): Promise<Detected | null> {
    try {
      const s = await invoke<{ name: string; port: number; detection: { label: string; command: string } }>('project_detect', { path, taken })
      return { name: s.name, port: s.port, kind: s.detection.label, command: s.detection.command }
    } catch {
      return null
    }
  }
  /**
   * Baris menurut config sekarang. Folder dikenali dari path sebenarnya, jadi symlink
   * ke project yang sudah ada tidak menjadi project kedua. Deteksi satu per satu:
   * port usulan harus berbeda antar folder.
   */
  async function lookUp(folders: WsFolder[], source: string): Promise<Found> {
    const { projects } = config.value
    const groups = config.value.groups ?? []
    const group = groupFrom(source, groups)
    // Diambil sebelum menunggu: perubahan sesudahnya terlihat saat import.
    const known = projectKeys(projects)
    const paths = projects.map((p) => p.path)
    // Tanpa path sebenarnya, folder yang sama tidak bisa dipastikan: gagal, bukan menebak.
    const real = await realPaths([...folders.map((f) => f.path), ...paths]).catch((e) => { throw new Error(`Could not check the folders: ${String(e)}`) })
    const at = (f: WsFolder, i: number): WsFolder => {
      const path = real[i]
      if (!f.exists || f.unsupported) return f
      if (!path) return { ...f, exists: false }
      const same = paths.findIndex((_, n) => samePath(real[folders.length + n] ?? '', path))
      return { ...f, path: same < 0 ? path : paths[same] }
    }
    const taken = projects.map((p) => p.port ?? 0).filter((n) => n > 0)
    const rows: ImportRow[] = []
    for (const [i, folder] of folders.entries()) {
      const f = at(folder, i)
      const first = { ...rowOf(f, null, projects, groups, group?.id ?? null), asked: folder.path }
      if (first.state !== 'editor' || rows.some((r) => usable(r) && samePath(r.path, f.path))) { rows.push(first); continue }
      const found = await detect(f.path, taken)
      const row = { ...rowOf(f, found, projects, groups, group?.id ?? null), asked: folder.path }
      if (row.state === 'new' && found) taken.push(found.port)
      rows.push(row)
    }
    const list = dedupe(rows)
    return { known, rows: list, groupId: group?.id ?? null, updates: group?.name ?? '', staying: stayingIn(group?.id ?? null, list, projects).map(({ id, name }) => ({ id, name })) }
  }

  /** Pilih file, lalu tampilkan pratinjau. */
  async function pickFile(): Promise<void> {
    let file: string | string[] | null = null
    try {
      file = await openDialog({ multiple: false, title: 'Import .code-workspace', filters: [{ name: 'VS Code workspace', extensions: ['code-workspace'] }] })
    } catch (e) {
      toast.error(`Could not open the file picker: ${String(e)}`)
      return
    }
    if (typeof file === 'string') await read(file)
  }
  async function read(file: string): Promise<void> {
    importError.value = null
    try {
      const cw = await readCodeWorkspace(file)
      if (!cw.folders.length) throw new Error('This file lists no folders.')
      const [found, applied] = await Promise.all([
        lookUp(cw.folders, file).catch((e: Error) => { importError.value = { title: 'The folders could not be checked', file, line: null, message: e.message, snippet: [] } }),
        codeWorkspaceSettings(file).catch(() => null),
      ])
      if (!found) return
      preview.value = { name: cw.name, source: file, applied, hasTasks: cw.ignored.includes('tasks'), changed: false, ...found }
    } catch (e) {
      importError.value = parseImportError(file, e instanceof Error ? e.message : String(e))
    }
  }
  /** Locate…: ganti folder yang tidak ditemukan. */
  async function locate(row: ImportRow): Promise<void> {
    const p = preview.value
    if (!p) return
    const picked = await openDialog({ directory: true, multiple: false, title: `Locate ${row.name}` }).catch(() => null)
    if (typeof picked !== 'string') return
    const folders = p.rows.map((r) => (r === row ? { ...folderOf(r), path: picked, exists: true } : folderOf(r)))
    try {
      const found = await lookUp(folders, p.source)
      if (preview.value === p) Object.assign(p, found)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e))
    }
  }

  const ready = computed(() => preview.value?.rows.filter(usable) ?? [])
  const skipped = computed(() => preview.value?.rows.filter((r) => !usable(r)) ?? [])
  const single = computed(() => !!preview.value && isSingle(preview.value.rows))

  /** Buka di Kova Editor tanpa menambah apa pun ke Projects. */
  async function openOnly(): Promise<void> {
    const p = preview.value
    const folders = ready.value.map((r) => r.path)
    preview.value = null
    if (p && folders.length) await entry.run(() => openWorkspace(p.name, folders, p.source), p.name)
  }
  async function confirm(): Promise<void> {
    const p = preview.value
    if (!p || busy.value || !ready.value.length) return
    busy.value = true
    try {
      const n = ready.value.length
      const seen = decisions(p.rows, p.groupId, p.staying.map((x) => x.id))
      let done: ImportPlan | null = null
      for (let i = 0; i < TRIES && !done; i++) {
        // Folder diperiksa lagi: project atau symlink bisa berubah sejak pratinjau tampil.
        const found = await lookUp(p.rows.map(folderOf), p.source)
        if (preview.value !== p) return
        const staying = found.staying.map((x) => x.id)
        Object.assign(p, found)
        if (decisions(found.rows, found.groupId, staying) !== seen) break
        // Dihitung di dalam antrean tulis, dari config yang benar-benar akan diganti.
        await changeProjects((projects, groups) => {
          done = planImport(found.rows, { ...p, staying }, projects, groups, () => crypto.randomUUID())
          return done && (done.groupId || done.projectId) ? done : null
        })
      }
      if (!done) { p.changed = true; return }
      done = done as ImportPlan
      if (!done.groupId && !done.projectId) return await openOnly()
      preview.value = null
      actions.selectRequest.value = done.groupId ? `group:${done.groupId}` : done.projectId
      toast.show(done.groupId ? `${p.updates ? 'Updated' : 'Imported'} ${p.updates || p.name} with ${n} folder${n === 1 ? '' : 's'}.` : `Kova Editor uses the settings from ${p.name}.code-workspace for this project.`)
    } catch (e) {
      toast.error(`Could not import ${p.name}: ${String(e)}`)
    } finally {
      busy.value = false
    }
  }
  /** Buka file itu di Kova Editor pada baris yang salah. */
  async function openErrorInEditor(): Promise<void> {
    const err = importError.value
    if (err) await entry.run(() => openEditor(err.file.replace(/[\\/][^\\/]*$/, ''), err.file, err.line), err.file)
  }

  return { preview, importError, busy, ready, skipped, single, pickFile, read, locate, openOnly, confirm, openErrorInEditor }
}
