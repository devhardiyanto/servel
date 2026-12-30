// Import `.code-workspace` ke Projects (canvas W2, W3, W9). Kova hanya membaca file
// itu: folder menjadi grup, dan setting-nya dipakai Kova Editor.
import { computed, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { codeWorkspaceSettings, openEditor, openWorkspace, readCodeWorkspace, type AppliedSettings, type WsFolder } from '@/editor/api'
import { useConfig } from '@/composables/useConfig'
import { useEditorEntry } from '@/composables/useEditorEntry'
import { useProjectActions } from '@/composables/useProjectActions'
import { useToast } from '@/composables/useToast'
import { groupFrom, isSingle, planImport, rowOf, usable, type Detected, type ImportRow } from '@/utils/workspaceImport'

export interface WorkspacePreview {
  name: string
  source: string
  rows: ImportRow[]
  /** W9/W10: setting di file itu, dipakai dan tidak. */
  applied: AppliedSettings | null
  hasTasks: boolean
  /** Grup yang sudah berasal dari file ini. */
  updates: string
}

/** W3: file yang gagal dibaca, dengan baris dan kolomnya. */
export interface ImportError {
  file: string
  line: number | null
  message: string
  /** [nomor baris, isi] di sekitar error. */
  snippet: [number, string][]
}

/** Pecah error `jsonc:<baris>:<kolom>:<pesan>\n<n>|<isi>…` dari Rust. */
export function parseImportError(file: string, raw: string): ImportError {
  const [head, ...rest] = raw.split('\n')
  const m = /^jsonc:(\d+):\d+:(.*)$/.exec(head)
  if (!m) return { file, line: null, message: raw, snippet: [] }
  const snippet = rest
    .map((l) => /^(\d+)\|(.*)$/.exec(l))
    .filter((x): x is RegExpExecArray => !!x)
    .map((x) => [Number(x[1]), x[2]] as [number, string])
  const message = m[2].replace(/^The file could not be read: /, '')
  return { file, line: Number(m[1]), message: message.charAt(0).toUpperCase() + message.slice(1), snippet }
}

const preview = ref<WorkspacePreview | null>(null)
const importError = ref<ImportError | null>(null)
const busy = ref(false)

export function useWorkspaceImport() {
  const { config, setProjects } = useConfig()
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
  /** Satu per satu: port usulan harus berbeda antar folder. */
  async function rowsFor(folders: WsFolder[], source: string, others: ImportRow[] = []): Promise<ImportRow[]> {
    const { projects } = config.value
    const groups = config.value.groups ?? []
    const target = groupFrom(source, groups)?.id ?? null
    const taken = [...projects.map((p) => p.port ?? 0), ...others.map((r) => (r.state === 'new' ? r.detected?.port ?? 0 : 0))].filter((n) => n > 0)
    const rows: ImportRow[] = []
    for (const f of folders) {
      const known = rowOf(f, null, projects, groups, target)
      if (known.state !== 'editor') { rows.push(known); continue }
      const found = await detect(f.path, taken)
      const row = rowOf(f, found, projects, groups, target)
      if (row.state === 'new' && found) taken.push(found.port)
      rows.push(row)
    }
    return rows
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
      const [rows, applied] = await Promise.all([rowsFor(cw.folders, file), codeWorkspaceSettings(file).catch(() => null)])
      preview.value = {
        name: cw.name, source: file, rows, applied, hasTasks: cw.ignored.includes('tasks'),
        updates: groupFrom(file, config.value.groups ?? [])?.name ?? '',
      }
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
    const [next] = await rowsFor([{ name: row.name, path: picked, exists: true, unsupported: null, written: row.written }], p.source, p.rows)
    if (preview.value === p) p.rows = p.rows.map((r) => (r === row ? next : r))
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
      const plan = planImport(p.rows, p, config.value.projects, config.value.groups ?? [], () => crypto.randomUUID())
      if (!plan.groupId && !plan.projectId) return await openOnly()
      await setProjects(plan.projects, plan.groups)
      preview.value = null
      actions.selectRequest.value = plan.groupId ? `group:${plan.groupId}` : plan.projectId
      toast.show(plan.groupId ? `${p.updates ? 'Updated' : 'Imported'} ${p.updates || p.name} with ${n} folder${n === 1 ? '' : 's'}.` : `Kova Editor uses the settings from ${p.name}.code-workspace for this project.`)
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
