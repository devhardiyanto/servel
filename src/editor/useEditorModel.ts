import { useTemplateRef, computed, markRaw, nextTick, reactive, ref, watch, type Ref } from 'vue'
import { EditorState } from '@codemirror/state'
import { EditorView } from '@codemirror/view'
import { getCurrentWindow } from '@tauri-apps/api/window'
import TerminalPanel from './TerminalPanel.vue'
import Explorer from './Explorer.vue'
import SearchPanel from './SearchPanel.vue'
import { type PickItem } from './QuickPick.vue'
import { type MenuItem } from './ContextMenu.vue'
import { type Server } from './lsp'
import { baseName, relPath, rootFor, samePath, tabHints } from './paths'
import type { Group, Tab } from './editorTypes'

export function useEditorModel() {

  const win = getCurrentWindow()
  const root = ref('')
  /** Semua folder jendela ini (workspace bisa beberapa; `root` = folder utama). */
  const roots = ref<string[]>([])
  const wsName = ref('')
  const multi = computed(() => roots.value.length > 1)
  const rootName = computed(() => wsName.value || baseName(root.value) || root.value)
  /** Folder workspace terdalam yang memuat path. */
  function rootOf(p: string): string {
    return rootFor(roots.value, p) ?? root.value
  }
  /** Path untuk ditampilkan: relatif ke foldernya, dengan nama folder bila workspace. */
  function relOf(p: string): string {
    const r = rootOf(p)
    const rel = relPath(p, r)
    return multi.value ? `${baseName(r)}/${rel}` : rel
  }
  const sep = computed(() => (root.value.includes('\\') ? '\\' : '/'))
  const loadError = ref('')
  const explorer = useTemplateRef<InstanceType<typeof Explorer>>('explorer')

  // Grup dan tab
  // state dan saved diberi markRaw: Vue tidak membungkus objek CodeMirror.
  let groupSeq = 0
  const groups = ref([{ key: ++groupSeq, tabs: [], active: -1, view: null }]) as Ref<Group[]>
  const fg = ref(0)
  const focused = computed<Group>(() => groups.value[fg.value] ?? groups.value[0])
  const current = computed<Tab | null>(() => focused.value.tabs[focused.value.active] ?? null)
  const allTabs = computed(() => groups.value.flatMap((g) => g.tabs))
  /** Keterangan di samping nama tab (folder, atau folder induk bila namanya sama). */
  const hints = computed(() => {
    const paths = allTabs.value.map((t) => t.path)
    const list = tabHints(paths, roots.value)
    return new Map(paths.map((p, i) => [p, list[i]]))
  })
  const hintOf = (t: Tab): string => hints.value.get(t.path) ?? ''
  const cursor = reactive({ line: 1, col: 1, sel: 0 })

  function activeOf(g: Group): Tab | null {
    return g.tabs[g.active] ?? null
  }
  function groupOfView(v: EditorView): Group | undefined {
    return groups.value.find((g) => g.view === v)
  }
  /** Grup tempat tab ini sedang tampil (aktif), bila ada. */
  function shownIn(t: Tab): Group | undefined {
    return groups.value.find((g) => activeOf(g) === t)
  }
  function locate(path: string): { gi: number; i: number } | null {
    for (let gi = 0; gi < groups.value.length; gi++) {
      const i = groups.value[gi].tabs.findIndex((t) => samePath(t.path, path))
      if (i >= 0) return { gi, i }
    }
    return null
  }
  function tabByPath(path: string): Tab | null {
    const at = locate(path)
    return at ? groups.value[at.gi].tabs[at.i] : null
  }

  function viewOf(t: Tab): EditorView | null {
    return shownIn(t)?.view ?? null
  }
  function docOf(t: Tab): EditorState {
    return viewOf(t)?.state ?? t.state
  }
  /** Ganti isi tab (bisa di-undo dengan Ctrl Z), aktif atau tidak. */
  function replaceDoc(t: Tab, text: string): void {
    const v = viewOf(t)
    const st = v?.state ?? t.state
    const tr = st.update({ changes: { from: 0, to: st.doc.length, insert: text } })
    if (v) v.dispatch(tr)
    else t.state = markRaw(tr.state)
  }

  const indexStale = ref(false)

  // Side bar
  const side = ref<'explorer' | 'search' | 'outline' | 'kova'>('explorer')

  const searchPanel = useTemplateRef<InstanceType<typeof SearchPanel>>('searchPanel')

  // Panel bawah: Problems, Output, Terminal
  type PanelTab = 'problems' | 'output' | 'terminal'
  const panelOpen = ref(false)
  const panelTab = ref<PanelTab>('terminal')
  const outputServer = ref<Server | null>(null)
  const termPanel = useTemplateRef<InstanceType<typeof TerminalPanel>>('termPanel')
  function togglePanel(tab: PanelTab): void {
    if (panelOpen.value && panelTab.value === tab) {
      panelOpen.value = false
      focused.value.view?.focus()
      return
    }
    panelOpen.value = true
    panelTab.value = tab
    if (tab === 'terminal') void nextTick(() => termPanel.value?.reveal())
  }
  function toggleTerminal(): void {
    togglePanel('terminal')
  }
  function newTerminal(): void {
    panelOpen.value = true
    panelTab.value = 'terminal'
    void nextTick(() => termPanel.value?.add())
  }
  /** `focus` false: fokus tetap di baris tab (panah kiri/kanan). */
  function showPanelTab(tab: PanelTab, focus = true): void {
    panelTab.value = tab
    if (tab === 'terminal') void nextTick(() => termPanel.value?.reveal(focus))
  }
  function hideTerminal(): void {
    panelOpen.value = false
    focused.value.view?.focus()
  }

  // Toast (opsional dengan satu tombol, mis. Undo)
  interface Toast { text: string; action?: { label: string; keys?: string; run: () => void } }
  const toastState = ref<Toast | null>(null)
  let toastTimer = 0
  function toast(text: string, action?: Toast['action']): void {
    toastState.value = { text, action }
    window.clearTimeout(toastTimer)
    toastTimer = window.setTimeout(() => (toastState.value = null), action ? 10000 : 5000)
  }
  function toastAction(): void {
    const a = toastState.value?.action
    toastState.value = null
    a?.run()
  }

  // Menu tab
  const menu = ref<{ x: number; y: number; items: MenuItem[] } | null>(null)

  const dirtyCount = computed(() => allTabs.value.filter((t) => t.dirty).length)
  /** File yang terakhir aktif, terbaru di depan (Quick Open, disimpan bersama sesi). */
  const recentPaths = ref<string[]>([])
  watch(() => current.value?.path, (p) => { if (p) recentPaths.value = [p, ...recentPaths.value.filter((x) => !samePath(x, p))].slice(0, 20) })
  /** File yang isinya kembali dari sesi sebelumnya (WS-F9). */
  const restoredPaths = ref<string[]>([])
  /** Berubah setiap kali isi tab berubah (untuk auto save setelah jeda). */
  const editTick = ref(0)

  const settingsOpen = ref(false)

  // Split (dua grup)
  async function ensureGroups(n: number): Promise<void> {
    while (groups.value.length < n) groups.value.push({ key: ++groupSeq, tabs: [], active: -1, view: null })
    await nextTick()
  }

  // Quick Open, palet, pilihan
  const qo = reactive({ open: false, text: '', label: 'Quick Open', placeholder: '', mode: 'quick' as 'quick' | 'pick', items: [] as PickItem[] })
  let pickResolve: ((v: PickItem | null) => void) | null = null

  function pick(items: PickItem[], placeholder: string, label = 'Select'): Promise<PickItem | null> {
    if (pickResolve) resolvePick(null)
    Object.assign(qo, { open: true, text: '', mode: 'pick', items, placeholder, label })
    return new Promise((r) => { pickResolve = r })
  }
  function resolvePick(v: PickItem | null): void {
    const r = pickResolve
    pickResolve = null
    r?.(v)
  }

  return {
    win, root, roots, wsName, multi, rootName, rootOf, relOf, sep, loadError, explorer, groups, fg,
    focused, current, allTabs, hintOf, cursor, activeOf, groupOfView, locate, tabByPath, viewOf, docOf,
    replaceDoc, indexStale, side, searchPanel, panelOpen, panelTab, outputServer, termPanel,
    togglePanel, toggleTerminal, newTerminal, showPanelTab, hideTerminal, toastState, toast,
    toastAction, menu, dirtyCount, restoredPaths, recentPaths, editTick, settingsOpen, ensureGroups, qo, pick, resolvePick,
  }
}

export type EditorModel = ReturnType<typeof useEditorModel>
