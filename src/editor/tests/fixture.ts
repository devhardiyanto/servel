import { vi } from 'vitest'
import { computed, ref } from 'vue'
import { EditorState } from '@codemirror/state'
import type { Group, Tab } from '../editorTypes'

export function makeTab(name: string, over: Partial<Tab> = {}): Tab {
  const doc = EditorState.create({ doc: name }).doc
  return {
    path: `/p/${name}`, name, rel: name, state: EditorState.create({ doc: `${name} edited` }), saved: doc, mtime: 1, eol: '\n', bom: false,
    encoding: 'utf-8', large: false, readonly: false, lang: 'Plain text', preview: false, dirty: true, banner: null, server: null, ...over,
  }
}

/** Model editor tanpa CodeMirror view: isi tab ada di `state`. */
export function makeModel(tabs: Tab[]) {
  const groups = ref([{ key: 1, tabs, active: 0, view: null }]) as unknown as { value: Group[] }
  const allTabs = computed(() => groups.value.flatMap((g) => g.tabs))
  const setDoc = (t: Tab, text: string) => { t.state = EditorState.create({ doc: text }) }
  return {
    groups, allTabs, fg: ref(0), focused: computed(() => groups.value[0]), current: computed(() => groups.value[0].tabs[0] ?? null), roots: ref(['/p']),
    docOf: (t: Tab) => t.state, viewOf: () => null, replaceDoc: setDoc,
    locate: (path: string) => { const i = groups.value[0].tabs.findIndex((t) => t.path === path); return i < 0 ? null : { gi: 0, i } },
    tabByPath: (path: string) => allTabs.value.find((t) => t.path === path) ?? null,
    explorer: ref(null), toast: vi.fn(), menu: ref(null), indexStale: ref(false), editTick: ref(0), dirtyCount: ref(0), relOf: (p: string) => p,
    panelOpen: ref(false), panelTab: ref('problems'), outputServer: ref(null), ensureGroups: vi.fn(), pick: vi.fn(), sep: ref('/'),
    /** Sama dengan `onUpdate` di useEditorViews saat pengguna mengetik. */
    type: (t: Tab, text: string) => { setDoc(t, t.state.doc.toString() + text); t.dirty = !t.state.doc.eq(t.saved) },
    text: (t: Tab) => t.state.doc.toString(),
  }
}

export function deferred<T>() {
  let resolve!: (v: T) => void
  let reject!: (e: unknown) => void
  const promise = new Promise<T>((a, b) => { resolve = a; reject = b })
  return { promise, resolve, reject }
}
/** Biarkan semua promise yang sudah selesai berjalan. */
export const settle = (): Promise<void> => new Promise((r) => setTimeout(r, 0))
