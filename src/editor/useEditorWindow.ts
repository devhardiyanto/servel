import { nextTick, onBeforeUnmount, onMounted } from 'vue'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import { editorRoot, errorText, watchFolder, editorWorkspace } from './api'
import { setupLsp, uriPath, checkIdle } from './lsp'
import { editorSettings, followSettings } from './settings'
import type { EditorModel } from './useEditorModel'
import type { EditorFiles } from './useEditorFiles'
import type { EditorSession } from './useEditorSession'
import type { EditorTools } from './useEditorTools'
import type { EditorSave } from './useEditorSave'
import type { EditorPanels } from './useEditorPanels'
import type { EditorKeys } from './useEditorKeys'

export function useEditorWindow(
  model: EditorModel, files: EditorFiles, session: EditorSession, tools: EditorTools,
  persistence: EditorSave, panels: EditorPanels, keys: EditorKeys, mayClose: () => Promise<boolean>,
) {
  const {
    win, root, roots, wsName, multi, rootName, sep, loadError, explorer, groups, focused, current,
    tabByPath, toast,
  } = model
  const { openFile, originOf, dropped } = files
  const { restoreBackups, saveSession, restoreSession } = session
  const { applyWorkspaceEdit } = tools
  const { checkDisk, onDiskChange, saveOnFocusChange } = persistence
  const { focusTree, loadApplied, refreshKovaMembership } = panels
  const { onKey } = keys

  let idleTimer: number | undefined

  let unFocus: (() => void) | null = null
  let unClose: (() => void) | null = null
  let unDrop: (() => void) | null = null
  let unSettings: (() => void) | null = null
  let unOpenAt: (() => void) | null = null
  let unSource: (() => void) | null = null
  onMounted(async () => {
    window.addEventListener('keydown', onKey)
    // W4: server tanpa file terbuka dihentikan setelah N menit (Settings › Editor).
    idleTimer = window.setInterval(() => checkIdle(editorSettings.stopIdleMinutes), 60_000)
    try {
      root.value = await editorRoot()
      const ws = await editorWorkspace().catch(() => null)
      roots.value = ws?.folders.length ? ws.folders : [root.value]
      wsName.value = ws && !ws.single ? ws.name : ''
      void refreshKovaMembership()
      void loadApplied()
    } catch (e) {
      loadError.value = errorText(e)
      return
    }
    document.title = multi.value ? `${rootName.value} (Workspace) · Kova Editor` : `${rootName.value} · Kova Editor`
    // F12 ke file lain: buka sebagai tab biasa, lalu kembalikan view-nya.
    setupLsp(root.value, {
      display: async (uri) => {
        await openFile(uriPath(uri, sep.value))
        return focused.value.view
      },
      notify: toast,
      applyEdit: applyWorkspaceEdit,
      isOpen: (p) => !!tabByPath(p),
    })
    unSettings = followSettings()
    await nextTick()
    await explorer.value?.init()
    unFocus = await win.onFocusChanged(({ payload }) => {
      if (payload) void checkDisk()
      else saveOnFocusChange()
    })
    // path:line dari Logs Kova (jendela sudah terbuka).
    unOpenAt = await getCurrentWebviewWindow().listen<{ path: string; line: number | null; origin?: string | null; note?: string | null }>('kova-editor-open', (ev) => {
      const { path, line, origin, note } = ev.payload
      void openFile(path, { line: line ?? undefined, external: true, origin: originOf(origin, note) })
    })
    // Folder yang sama dibuka dari grup lain: setting-nya mengikuti file asal grup itu.
    unSource = await getCurrentWebviewWindow().listen('kova-editor-source', async () => {
      const ws = await editorWorkspace().catch(() => null)
      wsName.value = ws && !ws.single ? ws.name : ''
      void loadApplied()
    })
    // Hot exit: menutup jendela tidak bertanya. Isi yang belum disimpan
    // ditulis ke cadangan dulu dan kembali saat folder ini dibuka lagi.
    unClose = await win.onCloseRequested(async (e) => {
      if (!(await mayClose())) return e.preventDefault()
      // Setelahnya, supaya path yang berubah selama menunggu ikut tercatat.
      saveSession()
    })
    unDrop = await getCurrentWebview().onDragDropEvent((ev) => {
      if (ev.payload.type === 'drop') void dropped(ev.payload.paths)
    })
    void watchFolder((paths) => void onDiskChange(paths)).catch((e) => toast(`File watcher is off: ${errorText(e)}. Changes from other programs show when the window gets focus.`))
    await restoreSession()
    await restoreBackups()
    // path:line dari Logs Kova (jendela baru): ?file=…&line=…
    const q = new URLSearchParams(location.search)
    const startFile = q.get('file')
    if (startFile) await openFile(startFile, { line: Number(q.get('line')) || undefined, external: true, origin: originOf(q.get('from'), q.get('note')) })
    if (!current.value) focusTree()
    else focused.value.view?.focus()
  })
  onBeforeUnmount(() => {
    window.removeEventListener('keydown', onKey)
    window.clearInterval(idleTimer)
    unFocus?.()
    unClose?.()
    unDrop?.()
    unSettings?.()
    unOpenAt?.()
    unSource?.()


    for (const g of groups.value) g.view?.destroy()
  })
}

export type EditorWindow = ReturnType<typeof useEditorWindow>
