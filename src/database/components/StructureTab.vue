<script setup lang="ts">
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import {
  asDbError, dbMigrationProjects, dbStructure, dbStructureApply, dbStructureMigration, dbStructurePreview,
  type MigrationProject, type SchemaChanges, type SchemaColumn, type SchemaForeignKey, type SchemaIndex, type TableSchema,
} from '../api'
import { invalidateCompletion } from '../queryState'
import { changeState, columnNames, draft, edits, toggleRemoved, type Draft } from '../schemaDraft'
import { columnKeys, foreignKeyActions, foreignKeyTarget, indexKind } from '../structureKeys'
import { confirm, connById, db, openDiagram, openTable, refreshConnection, tabCommands, tableTabId, toast, withWriteLock, type Tab } from '../store'
import LockChip from './LockChip.vue'
import Modal from './Modal.vue'

const props = defineProps<{ tab: Tab }>()
const emit = defineEmits<{ data: [] }>()
const table = props.tab.table!
const id = props.tab.connId!
const base = shallowRef<TableSchema>()
const columns = ref<Draft<SchemaColumn>[]>([])
const indexes = ref<Draft<SchemaIndex>[]>([])
const foreignKeys = ref<Draft<SchemaForeignKey>[]>([])
const section = ref<'Columns' | 'Indexes' | 'Foreign keys'>('Columns')
const sections = ['Columns', 'Indexes', 'Foreign keys'] as const
const error = ref('')
const loading = ref(false)
const busy = ref(false)
const preview = ref<string[] | null>(null)
const migrationOpen = ref(false)
const projects = ref<MigrationProject[]>([])
const projectId = ref('')
const conn = computed(() => connById(id))
const mssql = computed(() => conn.value?.kind === 'mssql')
const actions = computed(() => foreignKeyActions(conn.value?.kind))
const diff = computed<SchemaChanges>(() => ({ columns: edits(columns.value), indexes: edits(indexes.value), foreignKeys: edits(foreignKeys.value) }))
const changes = computed(() => diff.value.columns.length + diff.value.indexes.length + diff.value.foreignKeys.length)

watch(changes, (n) => { db.pending[props.tab.id] = n })
const live = <T,>(rows: Draft<T>[]) => rows.filter((r) => !r.deleted).map((r) => r.value)
const keys = computed(() => columnKeys(live(columns.value), live(indexes.value), live(foreignKeys.value)))
const primary = computed(() => live(columns.value).filter((c) => c.primaryKey).map((c) => c.name))

watch([base, () => props.tab.suggestedIndex], ([data, suggestion]) => {
  if (!data || !suggestion) return
  props.tab.suggestedIndex = undefined
  section.value = 'Indexes'
  if (!data.columns.some((column) => column.name === suggestion.column)) {
    toast('The suggested column is no longer in the table.')
    return
  }
  if (indexes.value.some((entry) => !entry.deleted && entry.value.columns[0] === suggestion.column)) {
    toast('An index already starts with this column.')
    return
  }
  indexes.value.push(draft({ name: suggestion.name, columns: [suggestion.column], unique: false, editable: true }))
})

async function load(force = false): Promise<void> {
  if (busy.value || loading.value) return
  if (force && changes.value && !(await confirm({ title: 'Discard structure changes?', body: 'Reload the table structure from the database.', action: 'Reload structure' }))) return
  loading.value = true
  error.value = ''
  try {
    const data = await dbStructure(id, table)
    base.value = data
    columns.value = data.columns.map((c) => draft(c, true))
    indexes.value = data.indexes.map((i) => draft(i, true))
    foreignKeys.value = data.foreignKeys.map((f) => draft(f, true))
    preview.value = null
  } catch (e) { error.value = asDbError(e).detail || asDbError(e).message }
  finally { loading.value = false }
}

async function review(): Promise<void> {
  if (!base.value || busy.value || !changes.value) return
  busy.value = true
  error.value = ''
  try { preview.value = await dbStructurePreview(id, table, base.value, diff.value) }
  catch (e) { error.value = asDbError(e).detail || asDbError(e).message }
  finally { busy.value = false }
}

async function apply(): Promise<void> {
  const expected = base.value
  const reviewed = preview.value
  const changesToApply = diff.value
  if (!expected || !reviewed?.length || busy.value) return
  preview.value = null
  busy.value = true
  try {
    const done = await withWriteLock(id, async () => {
      await dbStructureApply(id, table, expected, changesToApply, reviewed)
      return true
    })
    if (!done) return
    invalidateCompletion(id)
    toast(`Updated ${table.name}.`)
    void refreshConnection(id)
    tabCommands.get(tableTabId(id, table))?.refresh?.()
    busy.value = false
    await load()
  } catch (e) { error.value = asDbError(e).detail || asDbError(e).message }
  finally { busy.value = false }
}

async function migrate(): Promise<void> {
  if (!base.value || !projectId.value || !changes.value || busy.value) return
  busy.value = true
  error.value = ''
  try {
    await dbStructureMigration(id, table, base.value, diff.value, projectId.value)
    migrationOpen.value = false
    toast('Migration created. Run it from Artisan when ready.')
  } catch (e) { error.value = asDbError(e).detail || asDbError(e).message }
  finally { busy.value = false }
}

function add(): void {
  if (section.value === 'Columns') columns.value.push(draft({ name: '', dataType: mssql.value ? 'nvarchar(255)' : 'TEXT', nullable: true, default: null,
    autoIncrement: false, primaryKey: false, comment: '', editable: true }))
  else if (section.value === 'Indexes') indexes.value.push(draft({ name: '', columns: [], unique: false, editable: true }))
  else foreignKeys.value.push(draft({ name: '', columns: [], targetSchema: null, targetTable: '', targetColumns: [],
    onDelete: 'NO ACTION', onUpdate: 'NO ACTION', editable: true }))
}

const input = (event: Event) => (event.target as HTMLInputElement).value

onMounted(() => {
  tabCommands.set(props.tab.id, { refresh: () => { void load(true) }, save: () => { void review() }, running: () => busy.value })
  void load()
  void dbMigrationProjects(id).then((list) => {
    projects.value = list
    projectId.value = list.length === 1 ? list[0].id : ''
  }).catch((e) => toast(asDbError(e).message))
})
</script>

<template>
  <div class="bs-shell">
    <div class="dq-toolbar">
      <button class="kd-btn sm" type="button" @click="tab.embedded ? emit('data') : openTable(id, table)">Data</button>
      <strong>{{ table.name }}</strong>
      <div class="kd-seg" role="group" aria-label="Structure sections">
        <button v-for="item in sections" :key="item" type="button" :aria-pressed="section === item" @click="section = item">{{ item }}<span v-if="item !== 'Columns'" class="kd-faint bs-count">{{ item === 'Indexes' ? indexes.length : foreignKeys.length }}</span></button>
      </div>
      <button class="kd-btn sm" type="button" :disabled="!base || busy || loading" @click="add">
        {{ section === 'Columns' ? 'Add column' : section === 'Indexes' ? 'Add index' : 'Add foreign key' }}
      </button>
      <button class="kd-btn sm quiet" type="button" :disabled="busy || loading" @click="load(true)">Reload</button>
      <span class="kd-sp"></span>
      <button v-if="projects.length" class="kd-btn sm" type="button" :disabled="!changes || busy" @click="migrationOpen = true">Create migration instead</button>
      <button class="kd-btn sm pri" type="button" :disabled="!changes || busy || loading" @click="review">Review DDL</button>
      <LockChip v-if="conn?.production" :conn-id="id" compact />
      <button v-if="!tab.embedded" class="kd-btn sm quiet" type="button" @click="openDiagram(id, table.database, table)">ER diagram</button>
    </div>
    <p v-if="error" class="dq-notice" role="alert">{{ error }}</p>
    <p v-if="loading" class="dq-summary" role="status">Loading structure…</p>
    <p v-else-if="!base" class="dq-summary">Structure is unavailable.</p>
    <div v-else class="bs-grid">
      <table v-if="section === 'Columns'">
        <thead><tr><th>Name</th><th>Type</th><th>Null</th><th>Default</th><th>Key</th><th>Auto increment</th><th>Comment</th><th>Action</th></tr></thead>
        <tbody>
          <tr v-for="(r,i) in columns" :key="r.key" :class="changeState(r)">
            <td><input v-model="r.value.name" class="kd-input" :aria-label="`Column ${i+1} name`" :disabled="r.deleted || !r.value.editable"></td>
            <td><input v-model="r.value.dataType" class="kd-input" aria-label="Column type" :disabled="r.deleted || !r.value.editable"></td>
            <td><input v-model="r.value.nullable" type="checkbox" aria-label="Allow null" :disabled="r.deleted || !r.value.editable || r.value.primaryKey"></td>
            <td><input :value="r.value.default ?? ''" class="kd-input mono" aria-label="Default expression" placeholder="No default"
              :disabled="r.deleted || !r.value.editable" @input="r.value.default = input($event) || null"></td>
            <td class="bs-key"><span v-for="k in keys[r.value.name] ?? []" :key="k" class="kd-tag" :class="k.toLowerCase()">{{ k }}</span></td>
            <td><input v-model="r.value.autoIncrement" type="checkbox" aria-label="Auto increment" :disabled="r.deleted || !r.value.editable || conn?.kind === 'sqlite' || (mssql && !!r.before)" :title="mssql && r.before ? 'SQL Server sets auto increment only when a column is added' : undefined"></td>
            <td><input v-model="r.value.comment" class="kd-input" aria-label="Column comment" :disabled="r.deleted || !r.value.editable || conn?.kind === 'sqlite'"></td>
            <td><button v-if="r.value.editable && !r.value.primaryKey" class="kd-btn sm quiet" type="button" @click="toggleRemoved(columns,r)">{{ r.deleted ? 'Restore' : 'Remove' }}</button><span v-else>Protected</span></td>
          </tr>
        </tbody>
      </table>
      <table v-else-if="section === 'Indexes'">
        <thead><tr><th>Name</th><th>Columns</th><th>Unique</th><th>Action</th></tr></thead>
        <tbody><tr v-for="r in indexes" :key="r.key" :class="changeState(r)">
          <td><input v-model="r.value.name" class="kd-input" aria-label="Index name" :disabled="r.deleted || !r.value.editable"></td>
          <td><input :value="r.value.columns.join(', ')" class="kd-input" aria-label="Index columns, comma separated" :disabled="r.deleted || !r.value.editable" @change="r.value.columns=columnNames(input($event))"></td>
          <td><input v-model="r.value.unique" type="checkbox" aria-label="Unique index" :disabled="r.deleted || !r.value.editable"></td>
          <td><button v-if="r.value.editable" class="kd-btn sm quiet" type="button" @click="toggleRemoved(indexes,r)">{{ r.deleted ? 'Restore' : 'Remove' }}</button><span v-else>Protected</span></td>
        </tr></tbody>
      </table>
      <table v-else>
        <thead><tr><th>Name</th><th>Columns</th><th>Target schema</th><th>Target table</th><th>Target columns</th><th>On delete</th><th>On update</th><th>Action</th></tr></thead>
        <tbody><tr v-for="r in foreignKeys" :key="r.key" :class="changeState(r)">
          <td><input v-model="r.value.name" class="kd-input" aria-label="Foreign key name" :disabled="r.deleted || !r.value.editable"></td>
          <td><input :value="r.value.columns.join(', ')" class="kd-input" aria-label="Foreign key columns, comma separated" :disabled="r.deleted || !r.value.editable" @change="r.value.columns=columnNames(input($event))"></td>
          <td><input :value="r.value.targetSchema ?? ''" class="kd-input" aria-label="Referenced schema" :disabled="r.deleted || !r.value.editable" @input="r.value.targetSchema=input($event)||null"></td>
          <td><input v-model="r.value.targetTable" class="kd-input" aria-label="Referenced table" :disabled="r.deleted || !r.value.editable"></td>
          <td><input :value="r.value.targetColumns.join(', ')" class="kd-input" aria-label="Referenced columns, comma separated" :disabled="r.deleted || !r.value.editable" @change="r.value.targetColumns=columnNames(input($event))"></td>
          <td><select v-model="r.value.onDelete" class="kd-input" aria-label="On delete" :disabled="r.deleted || !r.value.editable"><option v-for="rule in actions" :key="rule">{{ rule }}</option></select></td>
          <td><select v-model="r.value.onUpdate" class="kd-input" aria-label="On update" :disabled="r.deleted || !r.value.editable"><option v-for="rule in actions" :key="rule">{{ rule }}</option></select></td>
          <td><button v-if="r.value.editable" class="kd-btn sm quiet" type="button" @click="toggleRemoved(foreignKeys,r)">{{ r.deleted ? 'Restore' : 'Remove' }}</button><span v-else>Protected</span></td>
        </tr></tbody>
      </table>
      <div v-if="section === 'Columns'" class="bs-cards">
        <section class="bs-card" aria-label="Indexes">
          <header><button type="button" class="kd-btn quiet sm" @click="section = 'Indexes'">Indexes</button><span class="kd-faint">{{ indexes.length }}</span></header>
          <p v-for="r in indexes" :key="r.key" :class="changeState(r)"><span class="mono">{{ r.value.name || 'unnamed' }}</span> <span class="kd-faint">({{ r.value.columns.join(', ') }}) · {{ indexKind(r.value, primary) }}</span><span v-if="changeState(r)" class="kd-tag">{{ changeState(r) === 'added' ? 'new' : changeState(r) }}</span></p>
          <p v-if="!indexes.length" class="kd-faint">No indexes.</p>
        </section>
        <section class="bs-card" aria-label="Foreign keys">
          <header><button type="button" class="kd-btn quiet sm" @click="section = 'Foreign keys'">Foreign keys</button><span class="kd-faint">{{ foreignKeys.length }}</span></header>
          <p v-for="r in foreignKeys" :key="r.key" :class="changeState(r)"><span class="mono">{{ r.value.name || 'unnamed' }}</span><br><span class="kd-faint">{{ foreignKeyTarget(r.value) }} · ON DELETE {{ r.value.onDelete }}</span></p>
          <p v-if="!foreignKeys.length" class="kd-faint">No foreign keys.</p>
        </section>
      </div>
      <p v-if="section === 'Indexes' && !indexes.length" class="dq-summary">No indexes.</p>
      <p v-if="section === 'Foreign keys' && !foreignKeys.length" class="dq-summary">No foreign keys.</p>
    </div>
    <div class="dq-summary" role="status">{{ changes }} pending {{ changes === 1 ? 'change' : 'changes' }}</div>
    <Modal v-if="preview" title="Review structure changes" @close="preview = null">
      <div class="kd-dbody"><pre class="bs-ddl" tabindex="0">{{ preview.join(';\n\n') }};</pre></div>
      <template #foot>
        <button class="kd-btn quiet" type="button" @click="preview = null">Cancel</button><span class="kd-sp"></span>
        <button class="kd-btn danger" type="button" :disabled="busy || !preview.length" @click="apply">Apply ALTER</button>
      </template>
    </Modal>
    <Modal v-if="migrationOpen" title="Create migration instead" @close="migrationOpen = false">
      <div class="kd-dbody kd-f">
        <label for="bs-project">Laravel project</label>
        <select id="bs-project" v-model="projectId" class="kd-input"><option value="">Choose a project</option><option v-for="p in projects" :key="p.id" :value="p.id">{{ p.name }}</option></select>
        <p class="kd-help">Kova opens the migration in Kova Editor. Run it from Artisan after reviewing it.</p>
        <p v-if="error" class="dq-notice" role="alert">{{ error }}</p>
      </div>
      <template #foot>
        <button class="kd-btn quiet" type="button" @click="migrationOpen = false">Cancel</button><span class="kd-sp"></span>
        <button class="kd-btn pri" type="button" :disabled="busy || !projectId" @click="migrate">Create migration</button>
      </template>
    </Modal>
  </div>
</template>
