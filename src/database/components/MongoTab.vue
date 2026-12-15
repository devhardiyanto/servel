<script setup lang="ts">
import JsonView from './JsonView.vue'
import { computed, nextTick, ref, watch } from 'vue'
import { asDbError, dbMongoCreateIndex, dbMongoDelete, dbMongoDropIndex, dbMongoFind, dbMongoFormat, dbMongoGet,
  dbMongoIndexes, dbMongoSave, dbMongoValidate, dbMongoValidation, type MongoDiagnostic, type MongoFind, type MongoPage,
  type MongoValidation } from '../api'
import { errorMessage } from '../databaseTools'
import { connect, connById, confirm, copyText, live, loadChildren, tabCommands, toast, withWriteLock, type Tab } from '../store'

const props = defineProps<{ tab: Tab }>()
const id = props.tab.connId!
const target = { database: props.tab.path![0], name: props.tab.path![1] }
const production = computed(() => connById(id)?.production)
const status = computed(() => live(id))
const section = ref<'documents' | 'indexes' | 'validation'>('documents')
const mode = ref<'json' | 'table'>('json')
const filter = ref('')
const sort = ref('')
const projection = ref('')
const limit = ref(50)
const page = ref<MongoPage | null>(null)
const request = ref<MongoFind>({ filter: '', sort: '', projection: '', offset: 0, limit: 50 })
const indexes = ref<string[] | null>(null)
const validation = ref<MongoValidation | null>(null)
const report = ref('')
const loading = ref(false)
const writing = ref(false)
const editor = ref(false)
const original = ref<string | null>(null)
const draft = ref('')
const diagnostic = ref<MongoDiagnostic | null>(null)
const validating = ref(false)
const editorError = ref('')
const editArea = ref<HTMLTextAreaElement | null>(null)
const indexForm = ref(false)
const indexKeys = ref('{"field": 1}')
const indexName = ref('')
const unique = ref(false)
let generation = 0

function record(json: string): Record<string, unknown> {
  return JSON.parse(json) as Record<string, unknown>
}
const display = (value: unknown) => typeof value === 'string' ? value : JSON.stringify(value)
const items = computed(() => (page.value?.documents ?? []).map((source) => ({ source, data: record(source) })))
const columns = computed(() => [...new Set(items.value.flatMap((row) => Object.keys(row.data)))])
const pending = computed(() => editor.value && draft.value !== (original.value ?? '{}'))

async function load(nextSection = section.value): Promise<void> {
  if (status.value.status !== 'connected') return
  section.value = nextSection
  const current = ++generation
  loading.value = true
  report.value = ''
  try {
    if (nextSection === 'documents') {
      const result = await dbMongoFind(id, target, request.value)
      if (current === generation) page.value = result
    } else if (nextSection === 'indexes') {
      const result = await dbMongoIndexes(id, target)
      if (current === generation) indexes.value = result
    } else {
      const result = await dbMongoValidation(id, target)
      if (current === generation) validation.value = result
    }
  } catch (error) { if (current === generation) report.value = errorMessage(asDbError(error)) }
  finally { if (current === generation) loading.value = false }
}

function find(): void {
  request.value = { filter: filter.value, sort: sort.value, projection: projection.value, offset: 0, limit: limit.value }
  void load('documents')
}
function navigate(step: number): void {
  request.value = { ...request.value, offset: Math.max(0, request.value.offset + step * request.value.limit) }
  void load('documents')
}
watch(() => status.value.status, (state) => {
  if (state === 'connected') void load()
  else {
    generation++
    page.value = null
    indexes.value = null
    validation.value = null
    loading.value = false
  }
}, { immediate: true })

watch([editor, draft], ([open, input], _, onCleanup) => {
  diagnostic.value = null
  validating.value = open
  if (!open) return
  let current = true
  const timer = setTimeout(async () => {
    try {
      const result = await dbMongoValidate(input)
      if (current) diagnostic.value = result
    } catch (error) {
      if (current) diagnostic.value = { message: asDbError(error).message, line: 1, column: 1 }
    } finally { if (current) validating.value = false }
  }, 120)
  onCleanup(() => { current = false; clearTimeout(timer) })
})

async function startEdit(source: string | null): Promise<void> {
  report.value = ''
  writing.value = true
  try {
    const full = source === null ? null : await dbMongoGet(id, target, source)
    original.value = full
    draft.value = full ?? '{}'
    editorError.value = ''
    validating.value = true
    editor.value = true
    await nextTick()
    editArea.value?.focus()
  } catch (error) { report.value = errorMessage(asDbError(error)) }
  finally { writing.value = false }
}

async function switchSection(next: typeof section.value): Promise<void> {
  if (writing.value || (next !== 'documents' && !await closeEditor())) return
  await load(next)
}
async function closeEditor(): Promise<boolean> {
  if (pending.value && !await confirm({ title: 'Discard document edits?', body: 'Your unsaved edits will be lost.', action: 'Discard', danger: true })) return false
  editor.value = false
  return true
}
async function formatDraft(): Promise<void> {
  const input = draft.value
  try {
    const formatted = await dbMongoFormat(input)
    if (input === draft.value) draft.value = formatted
  } catch (error) { editorError.value = errorMessage(asDbError(error)) }
}
async function saveDocument(): Promise<void> {
  if (!editor.value || validating.value || diagnostic.value || writing.value) return
  const input = draft.value
  const before = original.value
  writing.value = true
  editorError.value = ''
  try {
    if (await withWriteLock(id, () => dbMongoSave(id, target, before, input).then(() => true)) === null) return
    editor.value = false
    toast(before === null ? 'Document inserted.' : 'Document saved.')
    if (before === null) void loadChildren(id, [target.database], true)
    await load('documents')
  } catch (error) { editorError.value = errorMessage(asDbError(error)) }
  finally { writing.value = false }
}
async function deleteDocument(source: string, key: unknown): Promise<void> {
  if (!await confirm({ title: 'Delete this document?', body: `_id: ${display(key)}`, action: 'Delete document', danger: true })) return
  writing.value = true
  try {
    if (await withWriteLock(id, () => dbMongoDelete(id, target, source).then(() => true)) === null) return
    toast('Document deleted.')
    void loadChildren(id, [target.database], true)
    await load('documents')
  } catch (error) { report.value = errorMessage(asDbError(error)) }
  finally { writing.value = false }
}

function indexTitle(source: string): string {
  const doc = record(source)
  const options = doc.options as Record<string, unknown> | undefined
  return (typeof doc.name === 'string' ? doc.name : typeof options?.name === 'string' ? options.name : '')
}
async function createIndex(): Promise<void> {
  const form = { keys: indexKeys.value, name: indexName.value, unique: unique.value }
  if (writing.value || !await confirm({ title: 'Create index?', body: form.keys, action: 'Create index' })) return
  writing.value = true
  try {
    if (await withWriteLock(id, () => dbMongoCreateIndex(id, target, form).then(() => true)) === null) return
    indexForm.value = false
    toast('Index created.')
    await load('indexes')
  } catch (error) { report.value = errorMessage(asDbError(error)) }
  finally { writing.value = false }
}
async function dropIndex(name: string): Promise<void> {
  if (!await confirm({ title: 'Drop index?', body: name, action: 'Drop index', danger: true })) return
  writing.value = true
  try {
    if (await withWriteLock(id, () => dbMongoDropIndex(id, target, name).then(() => true)) === null) return
    toast('Index dropped.')
    await load('indexes')
  } catch (error) { report.value = errorMessage(asDbError(error)) }
  finally { writing.value = false }
}

tabCommands.set(props.tab.id, { refresh: () => { void load() }, running: () => writing.value, pending: () => Number(pending.value) })
</script>

<template>
  <section class="nr-work">
    <header class="dq-toolbar"><strong>{{ target.name }}</strong><span class="kd-faint">{{ target.database }}</span>
      <span class="kd-sp"></span>
      <div class="kd-seg" aria-label="Collection view">
        <button type="button" :aria-pressed="section === 'documents'" :disabled="writing" @click="switchSection('documents')">Documents</button>
        <button type="button" :aria-pressed="section === 'indexes'" :disabled="writing" @click="switchSection('indexes')">Indexes</button>
        <button type="button" :aria-pressed="section === 'validation'" :disabled="writing" @click="switchSection('validation')">Validation</button>
      </div>
    </header>
    <p v-if="production" class="dq-notice">Production connection. Writes require an unlock.</p>
    <div v-if="status.status !== 'connected'" class="nr-empty">
      <p v-if="status.status === 'connecting'" role="status">Connecting to MongoDB…</p>
      <template v-else>
        <p v-if="status.error" role="alert">{{ status.error.message }}</p>
        <p v-else>Connect to browse this collection.</p>
        <button type="button" class="kd-btn sm pri" @click="connect(id)">Connect</button>
      </template>
    </div>
    <template v-else>
      <p v-if="report" class="dq-notice" role="alert">{{ report }}</p>
      <p v-if="loading" role="status" class="kd-help">Loading {{ section }}…</p>
      <template v-if="section === 'documents'">
        <form class="nr-query" @submit.prevent="find" @keydown.ctrl.enter.prevent="find" @keydown.meta.enter.prevent="find">
          <label>Filter <textarea v-model="filter" class="kd-input nr-json-input" placeholder='{ "status": { "$gte": 500 } }' /></label>
          <label>Sort <textarea v-model="sort" class="kd-input nr-json-input" placeholder='{ "ts": -1 }' /></label>
          <label>Projection <textarea v-model="projection" class="kd-input nr-json-input" placeholder='{ "_id": 1, "status": 1 }' /></label>
          <label>Limit <select v-model.number="limit" class="kd-input"><option :value="50">50</option><option :value="100">100</option><option :value="500">500</option></select></label>
          <button class="kd-btn sm pri" type="submit" :disabled="loading || writing">Find</button>
        </form>
        <div class="nr-fields">
          <div class="kd-seg" aria-label="Document layout">
            <button type="button" :aria-pressed="mode === 'json'" @click="mode = 'json'">JSON</button>
            <button type="button" :aria-pressed="mode === 'table'" @click="mode = 'table'">Table</button>
          </div>
          <button type="button" class="kd-btn sm" :disabled="writing || editor" @click="startEdit(null)">Insert</button>
        </div>
        <div class="nr-mongo-layout" :class="{ 'with-editor': editor }">
          <div class="nr-documents">
            <p v-if="page && !items.length && !loading">No documents match this query.</p>
            <p v-else-if="!page && !loading && !report">Run a query to view documents.</p>
            <div v-if="mode === 'json'">
              <article v-for="(item, index) in items" :key="index" class="nr-document">
                <JsonView class="nr-code" :text="item.source" />
                <div class="nr-fields">
                  <button class="kd-btn sm" type="button" :disabled="editor || writing || !('_id' in item.data)" @click="startEdit(item.source)">Edit</button>
                  <button class="kd-btn sm quiet" type="button" @click="copyText(item.source, 'Document copied.')">Copy</button>
                  <button class="kd-btn sm danger" type="button" :disabled="editor || writing || !('_id' in item.data)"
                    @click="deleteDocument(item.source, item.data._id)">Delete</button>
                </div>
              </article>
            </div>
            <div v-else-if="items.length" class="nr-table-scroll">
              <table class="bd-grid">
                <thead><tr><th v-for="col in columns" :key="col">{{ col }}</th><th>Actions</th></tr></thead>
                <tbody><tr v-for="(item, index) in items" :key="index">
                  <td v-for="col in columns" :key="col">{{ display(item.data[col]) }}</td>
                  <td><div class="nr-fields">
                    <button class="kd-btn sm" type="button" :disabled="editor || writing || !('_id' in item.data)" @click="startEdit(item.source)">Edit</button>
                    <button class="kd-btn sm danger" type="button" :disabled="editor || writing || !('_id' in item.data)"
                      @click="deleteDocument(item.source, item.data._id)">Delete</button>
                  </div></td>
                </tr></tbody>
              </table>
            </div>
          </div>
          <aside v-if="editor" class="nr-editor" aria-label="Document editor">
            <h2>{{ original === null ? 'Insert document' : 'Edit document' }}</h2>
            <textarea ref="editArea" v-model="draft" class="kd-input nr-editor-input" aria-label="Document Extended JSON"
              :aria-invalid="!!diagnostic" :aria-describedby="diagnostic ? 'mongo-json-diagnostic' : undefined" :disabled="writing" spellcheck="false" />
            <p v-if="diagnostic" id="mongo-json-diagnostic" role="alert" class="dq-notice">Line {{ diagnostic.line }}, column {{ diagnostic.column }}: {{ diagnostic.message }}</p>
            <p v-else-if="validating" role="status" class="kd-help">Validating Extended JSON…</p>
            <p v-if="editorError" class="dq-notice" role="alert">{{ editorError }}</p>
            <div class="nr-fields">
              <button class="kd-btn sm" type="button" :disabled="writing || validating || !!diagnostic" @click="formatDraft">Format</button>
              <button class="kd-btn sm quiet" type="button" :disabled="writing" @click="closeEditor">Cancel</button>
              <button class="kd-btn sm pri" type="button" :disabled="writing || validating || !!diagnostic" @click="saveDocument">Save document</button>
            </div>
          </aside>
        </div>
        <footer v-if="page" class="nr-fields">
          <span>{{ items.length ? request.offset + 1 : 0 }}–{{ request.offset + items.length }} matching documents</span>
          <button type="button" class="kd-btn sm" :disabled="loading || !request.offset" @click="navigate(-1)">Previous</button>
          <button type="button" class="kd-btn sm" :disabled="loading || !page.hasMore" @click="navigate(1)">Next</button>
        </footer>
      </template>
      <template v-else-if="section === 'indexes'">
        <div class="nr-fields">
          <button type="button" class="kd-btn sm" :disabled="writing" @click="indexForm = !indexForm">{{ indexForm ? 'Cancel' : 'New index' }}</button>
          <button type="button" class="kd-btn sm quiet" :disabled="loading || writing" @click="load('indexes')">Refresh</button>
        </div>
        <form v-if="indexForm" class="nr-fields" @submit.prevent="createIndex">
          <label>Keys <input v-model="indexKeys" class="kd-input mono" aria-label="Index keys" required /></label>
          <label>Name <input v-model="indexName" class="kd-input" /></label>
          <label><input v-model="unique" type="checkbox" /> Unique</label>
          <button type="submit" class="kd-btn sm pri" :disabled="writing">Create index</button>
        </form>
        <p v-if="indexes && !indexes.length && !loading">No indexes found.</p>
        <div class="nr-documents">
          <article v-for="(index, position) in indexes" :key="position" class="nr-document">
            <header class="nr-fields"><strong>{{ indexTitle(index) || 'Index' }}</strong>
              <button class="kd-btn sm danger" type="button" :disabled="writing || !indexTitle(index) || indexTitle(index) === '_id_'"
                @click="dropIndex(indexTitle(index))">Drop</button></header>
            <pre class="nr-code">{{ index }}</pre>
          </article>
        </div>
      </template>
      <div v-else-if="validation" class="nr-documents">
        <div class="nr-fields"><span>Level: {{ validation.level }}</span><span>Action: {{ validation.action }}</span>
          <button type="button" class="kd-btn sm quiet" :disabled="loading" @click="load('validation')">Refresh</button></div>
        <p v-if="validation.validator === '{}'">This collection has no validator.</p>
        <JsonView v-else class="nr-code" :text="validation.validator" />
      </div>
    </template>
  </section>
</template>
