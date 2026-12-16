import { computed, ref, shallowRef, watch } from 'vue'
import { acceptCompletion, CompletionContext } from '@codemirror/autocomplete'
import { save } from '@tauri-apps/plugin-dialog'
import { Compartment, EditorState } from '@codemirror/state'
import { EditorView } from '@codemirror/view'
import {
  asDbError, dbQueryFileSave, dbQuerySplit, dbSchemaCompletion, dbTree, type CompletionTable,
  type DbKind, type QueryStatement,
} from '../api'
import { isBrowsable } from '../connections'
import { connById, connect, db, toast, type Tab } from '../store'
import { queryEditorHighlight, queryLanguage, snippetSource, statementAt } from '../queryEditor'
import { sqlFilter } from '../queryFiles'
import { completionCache, queryPreferences } from '../queryState'

export function useQueryDocument(props: { tab: Tab }, id: string) {
  const editor = shallowRef<EditorView>()
  const language = new Compartment()
  const preferences = new Compartment()
  const text = ref(props.tab.queryText ?? '')
  const databases = ref<string[]>([])
  const database = computed(() => props.tab.queryDatabase ?? '')
  const connection = computed(() => connById(props.tab.connId))
  const kind = computed<DbKind>(() => connection.value?.kind ?? 'sqlite')
  const targets = computed(() => db.connections.filter((c) => isBrowsable(c.kind) && (props.tab.embedded ? c.id === props.tab.connId : !c.id.startsWith('project-tab:'))))
  const metadata = shallowRef<CompletionTable[]>([])
  const metadataStatus = ref('')
  const targetError = ref('')
  const targetLoading = ref(false)
  const ready = computed(() => Boolean(connection.value) && !targetLoading.value && !targetError.value)
  const error = ref('')
  // One promise per connection/database, shared across query tabs. A
  // reconnected target gets fresh metadata via Refresh.
  async function loadMetadata(): Promise<void> {
    const conn = connection.value
    if (!queryPreferences.value.metadataCompletion || !conn || !isBrowsable(conn.kind)) return
    const name = database.value
    if (targetLoading.value && !name) return
    const key = JSON.stringify([conn.id, name])
    let pending = completionCache.get(key)
    if (!pending) {
      pending = dbSchemaCompletion(conn.id, name)
      completionCache.set(key, pending)
    }
    metadataStatus.value = 'Loading schema…'
    try {
      const tables = await pending
      if (connection.value?.id === conn.id && database.value === name) {
        metadata.value = tables
        metadataStatus.value = ''
      }
    } catch (e) {
      completionCache.delete(key)
      if (connection.value?.id === conn.id && database.value === name) metadataStatus.value = `Schema unavailable. ${asDbError(e).message}`
    }
  }

  watch(() => props.tab.connId, async (value, previous) => {
    databases.value = []
    targetError.value = ''
    if (previous !== undefined && previous !== value) props.tab.queryDatabase = ''
    if (!value) { targetLoading.value = false; return }
    const conn = connById(value)
    if (!conn || !isBrowsable(conn.kind)) { targetLoading.value = false; return }
    targetLoading.value = true
    try {
      if (!(await connect(value))) throw db.live[value]?.error ?? new Error('Could not connect.')
      const options = props.tab.embedded ? [props.tab.queryDatabase || conn.database] : (await dbTree(value, [])).map((node) => node.name)
      if (props.tab.connId !== value) return
      databases.value = options
      if (!options.includes(database.value)) props.tab.queryDatabase = options.includes(conn.database) ? conn.database : options[0] ?? ''
    } catch (e) {
      if (props.tab.connId === value) targetError.value = asDbError(e).message
    } finally {
      if (props.tab.connId === value) {
        targetLoading.value = false
        if (editor.value?.hasFocus) void loadMetadata()
      }
    }
  }, { immediate: true })

  watch([() => props.tab.connId, database], () => {
    metadata.value = []
    metadataStatus.value = ''
    if (editor.value?.hasFocus) void loadMetadata()
  })
  watch([kind, metadata, () => queryPreferences.value.metadataCompletion], () => editor.value?.dispatch({
    effects: language.reconfigure(queryLanguage(kind.value, queryPreferences.value.metadataCompletion ? metadata.value : [])),
  }))
  function editorOptions() {
    const prefs = queryPreferences.value
    return [EditorState.tabSize.of(prefs.tabSize), EditorView.theme({ '&': { fontSize: prefs.fontSize + 'px' } }),
      queryEditorHighlight(prefs.theme === 'light')]
  }
  watch(() => queryPreferences.value, () => editor.value?.dispatch({ effects: preferences.reconfigure(editorOptions()) }))
  function replaceText(value: string): void {
    const view = editor.value
    if (view) view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: value } })
  }

  async function saveFile(): Promise<void> {
    if (props.tab.queryPartial) return
    try {
      const file = props.tab.queryPath || await save({ title: 'Save SQL file', defaultPath: 'query.sql', filters: sqlFilter })
      if (!file) return
      const snapshot = text.value
      await dbQueryFileSave(file, snapshot)
      props.tab.queryPath = file
      props.tab.querySavedText = snapshot
      props.tab.title = file.split(/[\\/]/).pop() || props.tab.title
      db.pending[id] = Number(snapshot !== text.value)
      toast('Saved SQL file.')
    } catch (e) { error.value = asDbError(e).message }
  }

  async function formatSql(): Promise<void> {
    if (props.tab.queryPartial) return
    const dialect = kind.value === 'postgres' ? 'postgresql' : kind.value === 'mssql' ? 'transactsql' : kind.value
    try {
      const { format } = await import('sql-formatter')
      replaceText(format(text.value, { language: dialect === 'redis' || dialect === 'mongodb' ? 'sql' : dialect }))
    }
    catch (e) { error.value = e instanceof Error ? e.message : 'Could not format the SQL.' }
  }

  async function statements(mode: 'cursor' | 'selection' | 'all'): Promise<QueryStatement[]> {
    const view = editor.value
    if (!view) return []
    const range = view.state.selection.main
    if (mode === 'selection' && range.empty) return []
    const source = mode === 'selection' ? view.state.sliceDoc(range.from, range.to) : text.value
    const all = await dbQuerySplit(source, kind.value)
    if (mode !== 'cursor') return all
    const match = statementAt(all, source, range.head)
    return match ? [match] : []
  }

  const hasSelection = ref(false)
  function expandSnippet(view: EditorView): boolean {
    const range = view.state.selection.main
    if (view.state.readOnly || !range.empty) return false
    const context = new CompletionContext(view.state, range.head, false)
    const completion = snippetSource(context)
    const text = completion && view.state.sliceDoc(completion.from, range.head)
    const snippet = queryPreferences.value.snippets.find((s) => s.enabled && s.prefix === text)
    if (!completion || !snippet) return acceptCompletion(view)
    view.dispatch({ changes: { from: completion.from, to: range.head, insert: snippet.body },
      selection: { anchor: completion.from + snippet.body.length } })
    return true
  }

  return {
    editor, language, preferences, text, databases, database, connection, kind, targets, metadata,
    metadataStatus, targetError, targetLoading, ready, error, loadMetadata, editorOptions, saveFile,
    formatSql, statements, hasSelection, expandSnippet,
  }
}
