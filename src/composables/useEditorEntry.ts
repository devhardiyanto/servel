// Pintu masuk Kova Editor dari jendela utama (canvas S0, S1, S3, S5, W1):
// Open folder…, Open .code-workspace…, Recent, Open grup sebagai workspace,
// dan status jendela editor yang terbuka (tombol Open menjadi Show window).
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { codeWorkspaceSettings, openEditor, openRecentItem, openWorkspace, readCodeWorkspace, type AppliedSettings, type WsFolder } from '@/editor/api'
import { useToast } from '@/composables/useToast'
import { useConfig } from '@/composables/useConfig'
import { moveProject } from '@/utils/projectGroups'
import type { Project } from '@/types/mise'
import { samePath } from '@/utils/paths'

export interface RecentItem {
  key: string
  name: string
  folders: string[]
  workspace: boolean
  exists: boolean
  inKova: boolean
  open: boolean
  /** `.code-workspace` asalnya. */
  source: string | null
}

export interface OpenWindow {
  name: string
  folders: string[]
  single: boolean
}

/** Pratinjau sebelum workspace dibuka (W2): folder yang ada dan yang tidak. */
export interface WorkspacePreview {
  name: string
  source: string
  folders: WsFolder[]
  ignored: string[]
  /** W9/W10: setting di file itu, dipakai dan tidak. */
  applied: AppliedSettings | null
}

const recent = ref<RecentItem[]>([])
const windows = ref<OpenWindow[]>([])
const preview = ref<WorkspacePreview | null>(null)

/** W3: .code-workspace yang gagal dibaca, dengan baris dan kolomnya. */
export interface ImportError {
  file: string
  line: number | null
  column: number | null
  message: string
  /** [nomor baris, isi] di sekitar error. */
  snippet: [number, string][]
}
const importError = ref<ImportError | null>(null)

/** Pecah error `jsonc:<baris>:<kolom>:<pesan>\n<n>|<isi>…` dari Rust. */
export function parseImportError(file: string, raw: string): ImportError {
  const [head, ...rest] = raw.split('\n')
  const m = /^jsonc:(\d+):(\d+):(.*)$/.exec(head)
  if (!m) return { file, line: null, column: null, message: raw, snippet: [] }
  const snippet = rest
    .map((l) => /^(\d+)\|(.*)$/.exec(l))
    .filter((x): x is RegExpExecArray => !!x)
    .map((x) => [Number(x[1]), x[2]] as [number, string])
  return { file, line: Number(m[1]), column: Number(m[2]), message: m[3], snippet }
}

export function useEditorEntry() {
  const toast = useToast()

  async function refresh(): Promise<void> {
    try {
      const [r, w] = await Promise.all([invoke<RecentItem[]>('editor_recent'), invoke<OpenWindow[]>('editor_open_windows')])
      recent.value = r
      windows.value = w
    } catch {
      /* editor dimatikan atau perintah belum tersedia: menu tetap tanpa Recent */
    }
  }

  /** Jendela editor yang memuat folder ini, bila ada. */
  function windowFor(folder: string): OpenWindow | null {
    if (!folder) return null
    return windows.value.find((w) => w.folders.some((f) => samePath(f, folder))) ?? null
  }

  /** Jendela workspace dengan tepat folder-folder ini. */
  function workspaceWindow(folders: string[]): OpenWindow | null {
    if (!folders.length) return null
    return (
      windows.value.find((w) => w.folders.length === folders.length && folders.every((f) => w.folders.some((x) => samePath(x, f)))) ?? null
    )
  }

  async function run(fn: () => Promise<unknown>, what: string): Promise<void> {
    try {
      await fn()
    } catch (e) {
      toast.error(`Could not open ${what}: ${String(e)}`)
    } finally {
      void refresh()
    }
  }

  /** S1/S3: folder apa pun, project Kova atau bukan. Kova tidak menambahkannya diam-diam. */
  async function openFolder(): Promise<void> {
    let picked: string | string[] | null = null
    try {
      picked = await openDialog({ directory: true, multiple: false, title: 'Open folder in Kova Editor' })
    } catch (e) {
      toast.error(`Could not open the folder picker: ${String(e)}`)
      return
    }
    if (typeof picked === 'string') await run(() => openEditor(picked as string), picked)
  }

  async function openFolderPath(path: string): Promise<void> {
    await run(() => openEditor(path), path)
  }

  /** W2: baca `.code-workspace`, tampilkan pratinjau dulu. */
  async function openCodeWorkspace(): Promise<void> {
    let file: string | string[] | null = null
    try {
      file = await openDialog({
        multiple: false,
        title: 'Open .code-workspace',
        filters: [{ name: 'VS Code workspace', extensions: ['code-workspace'] }],
      })
    } catch (e) {
      toast.error(`Could not open the file picker: ${String(e)}`)
      return
    }
    if (typeof file !== 'string') return
    await readWorkspaceFile(file)
  }

  async function readWorkspaceFile(file: string): Promise<void> {
    importError.value = null
    try {
      const cw = await readCodeWorkspace(file)
      const applied = await codeWorkspaceSettings(file).catch(() => null)
      preview.value = { name: cw.name, source: file, folders: cw.folders, ignored: cw.ignored, applied }
    } catch (e) {
      importError.value = parseImportError(file, String(e))
    }
  }

  /** Buka file .code-workspace di Kova Editor pada baris error. */
  async function openImportErrorInEditor(): Promise<void> {
    const err = importError.value
    if (!err) return
    const dir = err.file.replace(/[\\/][^\\/]*$/, '')
    await run(() => openEditor(dir, err.file, err.line), err.file)
  }

  async function confirmPreview(): Promise<void> {
    const p = preview.value
    preview.value = null
    if (!p) return
    const folders = p.folders.filter((f) => f.exists && !f.unsupported).map((f) => f.path)
    // Satu folder (W9): dibuka seperti folder biasa, tanpa grup; setting file tetap dipakai.
    await run(() => openWorkspace(p.name, folders, p.source), p.name)
  }

  async function openGroup(name: string, folders: string[]): Promise<void> {
    if (!folders.length) {
      toast.error(`${name} has no project folders to open.`)
      return
    }
    await run(() => (folders.length === 1 ? openEditor(folders[0]) : openWorkspace(name, folders)), name)
  }

  async function openRecent(item: RecentItem): Promise<void> {
    if (!item.exists) {
      toast.show(`${item.name}: folder not found`, {
        tone: 'error',
        action: { label: 'Remove from Recent', run: () => void removeRecent(item) },
      })
      return
    }
    await run(() => openRecentItem(item), item.name)
  }

  async function removeRecent(item: RecentItem): Promise<void> {
    await invoke('editor_recent_remove', { key: item.key }).catch(() => undefined)
    await refresh()
  }

  /**
   * S4 Make a workspace: grup `name` dari `folders`. Folder yang belum jadi
   * project ditambahkan dengan hasil deteksi (tanpa dijalankan). Lalu workspace
   * dibuka dan jendela satu folder asalnya ditutup.
   */
  async function makeWorkspace(name: string, folders: string[]): Promise<void> {
    const cfg = useConfig()
    try {
      const members: Project[] = []
      for (const folder of folders) {
        let p = cfg.config.value.projects.find((x) => samePath(x.path, folder)) ?? null
        if (!p) {
          const taken = cfg.config.value.projects.map((x) => x.port ?? 0).filter((x) => x > 0)
          const s = await invoke<{ name: string; port: number; detection: { label: string; command: string } }>('project_detect', { path: folder, taken })
          p = await cfg.addProject(folder, { name: s.name, kind: s.detection.label || undefined, command: s.detection.command, port: s.port })
        }
        if (p) members.push(p)
      }
      if (members.length < 2) throw new Error('both folders must be on this PC')
      const group = await cfg.createGroup(name, members[0].id)
      let projects = cfg.config.value.projects
      for (const m of members.slice(1)) projects = moveProject(projects, cfg.config.value.groups ?? [], m.id, group.id, null)
      await cfg.setProjects(projects)
      await openWorkspace(name, members.map((m) => m.path))
      await invoke('editor_close_folder', { folder: folders[0] }).catch(() => undefined)
      toast.show(`Made the ${name} workspace with ${members.map((m) => m.name).join(' and ')}`)
    } catch (e) {
      toast.error(`Could not make the ${name} workspace: ${String(e)}`)
    } finally {
      void refresh()
    }
  }

  return {
    makeWorkspace,
    recent,
    windows,
    preview,
    importError,
    readWorkspaceFile,
    openImportErrorInEditor,
    refresh,
    windowFor,
    workspaceWindow,
    openFolder,
    openFolderPath,
    openCodeWorkspace,
    confirmPreview,
    openGroup,
    openRecent,
    removeRecent,
  }
}
