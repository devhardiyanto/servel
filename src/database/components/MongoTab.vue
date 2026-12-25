<script setup lang="ts">
// Koleksi MongoDB (KD-R2): dokumen sebagai JSON atau tabel, index, validator.
import JsonView from './JsonView.vue'
import MongoEditor from './MongoEditor.vue'
import MongoIndexes from './MongoIndexes.vue'
import MongoQuery from './MongoQuery.vue'
import TargetNotice from './TargetNotice.vue'
import Icon from './Icon.vue'
import { extendedText, mongoCommand, mongoRange } from '../mongoCommand'
import { computed, ref, watch } from 'vue'
import { asDbError, dbMongoCreateIndex, dbMongoDelete, dbMongoDropIndex, dbMongoFind, dbMongoFormat, dbMongoGet,
  dbMongoIndexes, dbMongoSave, dbMongoValidate, dbMongoValidation, type MongoDiagnostic, type MongoFind, type MongoIndexInput, type MongoPage,
  type MongoValidation } from '../api'
import { errorMessage } from '../databaseTools'
import { connect, connById, confirm, copyText, db, live, loadChildren, tabCommands, toast, withWriteLock, type Tab } from '../store'

const props = defineProps<{ tab: Tab }>()
const id = props.tab.connId!
const target = { database: props.tab.path![0], name: props.tab.path![1] }
const production = computed(() => connById(id)?.production)
/** Dokumen yang sedang diedit, untuk menandai kartunya. */
const editing = ref<string | null>(null)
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
const indexForm = ref(false)
let generation = 0

function record(json: string): Record<string, unknown> {
  return JSON.parse(json) as Record<string, unknown>
}
const display = (value: unknown) => typeof value === 'string' ? value : value === undefined ? '' : extendedText(value)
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
  if (state === 'connected') {
    void load()
    // Jumlah index untuk judul tab; gagal hanya mengosongkan angkanya.
    if (section.value !== 'indexes') void dbMongoIndexes(id, target).then((list) => { indexes.value = list }, () => {})
  }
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
    editing.value = source
    editor.value = true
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

async function createIndex(form: MongoIndexInput): Promise<void> {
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

watch(page, (value) => { db.rowCounts[props.tab.id] = value?.total ?? null })
tabCommands.set(props.tab.id, { refresh: () => { void load() }, running: () => writing.value, pending: () => Number(pending.value) })
</script>

<template>
  <section class="nr-coll">
    <TargetNotice v-if="production" :target="{ connectionId: id, database: target.database }" />
    <div v-if="status.status !== 'connected'" class="nr-empty bd-note">
      <p v-if="status.status === 'connecting'" class="kd-row" role="status"><span class="kd-spin" aria-hidden="true"></span>Connecting to MongoDB…</p>
      <template v-else>
        <p v-if="status.error" role="alert">{{ status.error.message }}</p>
        <p v-else>Connect to browse this collection.</p>
        <button type="button" class="kd-btn sm pri" @click="connect(id)">Connect</button>
      </template>
    </div>
    <template v-else>
      <MongoQuery v-if="section === 'documents'" v-model:filter="filter" v-model:sort="sort" v-model:projection="projection" v-model:limit="limit" :disabled="loading || writing" @find="find" />
      <div class="bd-tabs" role="tablist" aria-label="Collection view">
        <button v-for="t in (['documents', 'indexes', 'validation'] as const)" :key="t" type="button" role="tab" :aria-selected="section === t" :disabled="writing" @click="switchSection(t)">
          {{ t === 'documents' ? 'Documents' : t === 'validation' ? 'Validation' : indexes ? `Indexes · ${indexes.length}` : 'Indexes' }}</button>
        <span v-if="loading" class="kd-spin" role="status" :aria-label="`Loading ${section}`"></span>
        <span class="kd-sp"></span>
        <template v-if="section === 'documents'">
          <div class="kd-seg" role="radiogroup" aria-label="Document layout">
            <button type="button" role="radio" :aria-checked="mode === 'json'" @click="mode = 'json'">JSON</button>
            <button type="button" role="radio" :aria-checked="mode === 'table'" @click="mode = 'table'">Table</button>
          </div>
          <button type="button" class="kd-btn sm quiet" :disabled="writing || editor" @click="startEdit(null)"><Icon name="plus" />Insert</button>
        </template>
      </div>
      <p v-if="report" class="bd-error" role="alert">{{ report }}</p>
      <template v-if="section === 'documents'">
        <div class="nr-mongo-layout" :class="{ 'with-editor': editor }">
          <div class="nr-documents">
            <p v-if="page && !items.length && !loading" class="kd-help">No documents match this query.</p>
            <p v-else-if="!page && !loading && !report" class="kd-help">Run a query to view documents.</p>
            <template v-if="mode === 'json'">
              <article v-for="(item, index) in items" :key="index" class="nr-document" :class="{ on: editor && editing === item.source }">
                <div class="nr-actions">
                  <button class="kd-btn sm quiet" type="button" :disabled="editor || writing || !('_id' in item.data)" @click="startEdit(item.source)">Edit</button>
                  <button class="kd-btn sm quiet" type="button" @click="copyText(item.source, 'Document copied.')"><Icon name="copy" />Copy</button>
                  <button class="kd-ib" type="button" aria-label="Delete document" title="Delete document" :disabled="editor || writing || !('_id' in item.data)" @click="deleteDocument(item.source, item.data._id)"><Icon name="trash" /></button>
                </div>
                <JsonView class="nr-code" shell :text="item.source" />
              </article>
            </template>
            <div v-else-if="items.length" class="bd-table">
              <table class="bd-grid">
                <thead><tr><th class="rn">#</th><th v-for="col in columns" :key="col">{{ col }}</th><th></th></tr></thead>
                <tbody><tr v-for="(item, index) in items" :key="index">
                  <td class="rn">{{ request.offset + index + 1 }}</td><td v-for="col in columns" :key="col" class="cut" :title="display(item.data[col])">{{ display(item.data[col]) }}</td>
                  <td><div class="nr-row-act">
                    <button class="kd-btn sm quiet" type="button" :disabled="editor || writing || !('_id' in item.data)" @click="startEdit(item.source)">Edit</button>
                    <button class="kd-ib" type="button" aria-label="Delete document" title="Delete document" :disabled="editor || writing || !('_id' in item.data)" @click="deleteDocument(item.source, item.data._id)"><Icon name="trash" /></button>
                  </div></td>
                </tr></tbody>
              </table>
            </div>
          </div>
          <MongoEditor v-if="editor" v-model="draft" :is-new="original === null" :diagnostic="diagnostic" :validating="validating" :writing="writing" :error="editorError"
            @format="formatDraft" @cancel="closeEditor" @save="saveDocument" />
        </div>
        <footer v-if="page" class="bd-bar foot">
          <span class="nr-cmd" :title="mongoCommand(target.name, request)">{{ mongoCommand(target.name, request) }}</span><span class="kd-sp"></span>
          <span class="kd-help">{{ mongoRange(request, page) }} · {{ page.ms.toLocaleString('en-US') }} ms</span>
          <button type="button" class="kd-btn sm" :disabled="loading || !request.offset" @click="navigate(-1)">Previous</button>
          <button type="button" class="kd-btn sm" :disabled="loading || !page.hasMore" @click="navigate(1)">Next</button>
        </footer>
      </template>
      <MongoIndexes v-else-if="section === 'indexes'" v-model:adding="indexForm" :indexes="indexes" :loading="loading" :writing="writing" @create="createIndex" @drop="dropIndex" @refresh="load('indexes')" />
      <div v-else-if="validation" class="nr-documents">
        <p v-if="validation.validator === '{}'" class="kd-help">This collection has no validator. Documents can have any shape.</p>
        <template v-else>
          <p class="kd-help">Level: {{ validation.level }} · Action: {{ validation.action }}</p>
          <JsonView class="nr-code" :text="validation.validator" />
        </template>
      </div>
    </template>
  </section>
</template>
