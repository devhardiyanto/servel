<script setup lang="ts">
// Editor struktur (KD-S1): kolom, kartu index dan foreign key, lalu DDL yang
// selalu tampil sebelum dijalankan.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import {
  asDbError, dbMigrationProjects, dbStructure, dbStructureApply, dbStructureInfo, dbStructureMigration, dbStructurePreview,
  type MigrationProject, type SchemaChanges, type SchemaColumn, type SchemaForeignKey, type SchemaIndex, type TableInfo, type TableSchema,
} from '../api'
import { invalidateCompletion } from '../queryState'
import { changeState, draft, edits, incomplete, moveRow, positions, toggleRemoved, type Draft } from '../schemaDraft'
import { columnKeys, tableSummary } from '../structureKeys'
import { confirm, connById, db, openDiagram, openTable, refreshConnection, tabCommands, tableTabId, toast, withWriteLock, type Tab } from '../store'
import Icon from './Icon.vue'
import LockChip from './LockChip.vue'
import Modal from './Modal.vue'
import StructureDdl from './StructureDdl.vue'
import StructureKeys from './StructureKeys.vue'

const props = defineProps<{ tab: Tab }>()
const emit = defineEmits<{ data: [] }>()
const table = props.tab.table!
const id = props.tab.connId!
const base = shallowRef<TableSchema>()
const columns = ref<Draft<SchemaColumn>[]>([])
const indexes = ref<Draft<SchemaIndex>[]>([])
const foreignKeys = ref<Draft<SchemaForeignKey>[]>([])
const info = shallowRef<TableInfo | null>(null)
const error = ref('')
const loading = ref(false)
const busy = ref(false)
const preview = ref<string[] | null>(null)
const previewError = ref('')
const hint = ref('')
const ddl = ref<InstanceType<typeof StructureDdl>>()
const migrationOpen = ref(false)
const projects = ref<MigrationProject[]>([])
const projectId = ref('')
const conn = computed(() => connById(id))
const mssql = computed(() => conn.value?.kind === 'mssql')
// Hanya MySQL dan MariaDB yang bisa menaruh kolom baru di tengah tabel.
const movable = computed(() => conn.value?.kind === 'mysql' || conn.value?.kind === 'mariadb')
const diff = computed<SchemaChanges>(() => ({ after: movable.value ? positions(columns.value) : {}, columns: edits(columns.value), indexes: edits(indexes.value), foreignKeys: edits(foreignKeys.value) }))
const changes = computed(() => diff.value.columns.length + diff.value.indexes.length + diff.value.foreignKeys.length)

watch(changes, (n) => { db.pending[props.tab.id] = n })
const live = <T,>(rows: Draft<T>[]) => rows.filter((r) => !r.deleted).map((r) => r.value)
const keys = computed(() => columnKeys(live(columns.value), live(indexes.value), live(foreignKeys.value)))
const primary = computed(() => live(columns.value).filter((c) => c.primaryKey).map((c) => c.name))

watch([base, () => props.tab.suggestedIndex], ([data, suggestion]) => {
  if (!data || !suggestion) return
  props.tab.suggestedIndex = undefined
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
    reset(data)
    preview.value = null
    void dbStructureInfo(id, table).then((value) => { info.value = value }).catch(() => { info.value = null })
  } catch (e) { error.value = asDbError(e).detail || asDbError(e).message }
  finally { loading.value = false }
}

let sequence = 0
let timer = 0
/** DDL dibuat ulang setelah ketikan berhenti; jawaban lama diabaikan. */
watch(() => JSON.stringify(diff.value), () => {
  const token = ++sequence
  window.clearTimeout(timer)
  preview.value = null
  previewError.value = ''
  hint.value = incomplete(diff.value)
  if (!base.value || !changes.value || hint.value) return
  timer = window.setTimeout(() => {
    const expected = base.value
    if (!expected) return
    dbStructurePreview(id, table, expected, diff.value).then((sql) => { if (token === sequence) preview.value = sql })
      .catch((e) => { if (token === sequence) previewError.value = asDbError(e).message })
  }, 250)
})
onBeforeUnmount(() => { sequence++; window.clearTimeout(timer) })

function reset(data: TableSchema): void {
  columns.value = data.columns.map((c) => draft(c, true))
  indexes.value = data.indexes.map((i) => draft(i, true))
  foreignKeys.value = data.foreignKeys.map((f) => draft(f, true))
}

async function apply(): Promise<void> {
  const expected = base.value
  const reviewed = preview.value
  const changesToApply = diff.value
  if (!expected || !reviewed?.length || busy.value) return
  const dropped = changesToApply.columns.filter((c) => !c.value).map((c) => c.original)
  if (dropped.length && !(await confirm({ title: `Drop ${dropped.length === 1 ? `column ${dropped[0]}` : `${dropped.length} columns`}?`,
    body: `The data in ${dropped.join(', ')} is deleted from ${table.name}. This cannot be undone.`, action: 'Apply ALTER', danger: true }))) return
  busy.value = true
  error.value = ''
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

function startMigration(): void {
  if (projects.value.length === 1) void migrate()
  else migrationOpen.value = true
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

function add(kind: 'column' | 'index' | 'key'): void {
  if (kind === 'column') {
    const row = draft<SchemaColumn>({ name: '', dataType: mssql.value ? 'nvarchar(255)' : 'TEXT', nullable: true, default: null, autoIncrement: false, primaryKey: false, comment: '', editable: true })
    columns.value.push(row)
    void nextTick(() => document.getElementById(`st-${row.key}`)?.focus())
  } else if (kind === 'index') indexes.value.push(draft({ name: '', columns: [], unique: false, editable: true }))
  else foreignKeys.value.push(draft({ name: '', columns: [], targetSchema: null, targetTable: '', targetColumns: [], onDelete: 'NO ACTION', onUpdate: 'NO ACTION', editable: true }))
}

const dirty = (row: Draft<SchemaColumn>, field: keyof SchemaColumn) => !!row.before && !row.deleted && row.before[field] !== row.value[field]
const input = (event: Event) => (event.target as HTMLInputElement).value

onMounted(() => {
  tabCommands.set(props.tab.id, { refresh: () => { void load(true) }, save: () => ddl.value?.focus(), running: () => busy.value })
  void load()
  void dbMigrationProjects(id).then((list) => {
    projects.value = list
    projectId.value = list.length === 1 ? list[0].id : ''
  }).catch((e) => toast(asDbError(e).message))
})
</script>

<template>
  <div class="bs-shell">
    <div class="st-bar" role="toolbar" aria-label="Structure">
      <strong>{{ table.name }}</strong><span v-if="info" class="kd-help">{{ tableSummary(info) }}</span>
      <LockChip v-if="conn?.production" :conn-id="id" compact />
      <span class="kd-sp"></span>
      <button class="kd-ib" type="button" aria-label="Data" title="Data" @click="tab.embedded ? emit('data') : openTable(id, table)"><Icon name="table" /></button>
      <button v-if="!tab.embedded" class="kd-ib" type="button" aria-label="ER diagram" title="ER diagram" @click="openDiagram(id, table.database, table)"><Icon name="schema" /></button>
      <button class="kd-btn sm quiet" type="button" :disabled="!base || busy || loading" @click="add('column')"><Icon name="plus" />Column</button>
      <button class="kd-btn sm quiet" type="button" :disabled="!base || busy || loading" @click="add('index')"><Icon name="plus" />Index</button>
      <button class="kd-btn sm quiet" type="button" :disabled="!base || busy || loading || conn?.kind === 'sqlite'" :title="conn?.kind === 'sqlite' ? 'SQLite needs a rebuilt table to change foreign keys' : undefined" @click="add('key')"><Icon name="plus" />Foreign key</button>
      <button class="kd-btn sm" type="button" :disabled="busy || loading" @click="load(true)"><Icon name="refresh" />Refresh</button>
    </div>
    <p v-if="error" class="dq-notice" role="alert">{{ error }}</p>
    <p v-if="loading && !base" class="dq-summary" role="status">Loading structure…</p>
    <p v-else-if="!base" class="dq-summary">Structure is unavailable.</p>
    <div v-else class="st-body">
      <table class="st-grid">
        <thead><tr><th class="rn">#</th><th>name</th><th>type</th><th class="ck">null</th><th>default</th><th>key</th><th class="ck" title="Auto increment">auto</th><th>comment</th><th class="act"><span class="st-sr">actions</span></th></tr></thead>
        <tbody>
          <tr v-for="(r, i) in columns" :key="r.key" :class="changeState(r)">
            <td class="rn">{{ r.before ? i + 1 : '+' }}</td>
            <td :class="{ dirty: dirty(r, 'name') }"><input :id="`st-${r.key}`" v-model="r.value.name" :aria-label="`Column ${i + 1} name`" spellcheck="false" :disabled="r.deleted || !r.value.editable"></td>
            <td :class="{ dirty: dirty(r, 'dataType') }"><input v-model="r.value.dataType" :title="r.value.dataType" aria-label="Column type" spellcheck="false" :disabled="r.deleted || !r.value.editable"></td>
            <td class="ck" :class="{ dirty: dirty(r, 'nullable') }"><input v-model="r.value.nullable" type="checkbox" aria-label="Allow null" :disabled="r.deleted || !r.value.editable || r.value.primaryKey"></td>
            <td :class="{ dirty: dirty(r, 'default') }"><input :value="r.value.default ?? ''" :title="r.value.default ?? ''" aria-label="Default expression" :placeholder="r.value.nullable ? 'NULL' : 'none'" spellcheck="false" :disabled="r.deleted || !r.value.editable" @input="r.value.default = input($event) || null"></td>
            <td class="ky"><span v-for="k in keys[r.value.name] ?? []" :key="k" :class="k === 'PK' ? 'pk' : ['kd-tag', k.toLowerCase()]"><Icon v-if="k === 'PK'" name="key" :size="12" />{{ k }}</span></td>
            <td class="ck" :class="{ dirty: dirty(r, 'autoIncrement') }"><input v-model="r.value.autoIncrement" type="checkbox" aria-label="Auto increment" :disabled="r.deleted || !r.value.editable || conn?.kind === 'sqlite' || (mssql && !!r.before)"
              :title="mssql && r.before ? 'SQL Server sets auto increment only when a column is added' : undefined"></td>
            <td :class="{ dirty: dirty(r, 'comment') }"><input v-model="r.value.comment" class="tx" :title="r.value.comment" aria-label="Column comment" :disabled="r.deleted || !r.value.editable || conn?.kind === 'sqlite'"></td>
            <td class="act">
              <template v-if="movable && !r.before">
                <button type="button" class="kd-ib" aria-label="Move column up" title="Move up" :disabled="i <= 1" @click="moveRow(columns, r, -1)"><Icon name="up" /></button>
                <button type="button" class="kd-ib" aria-label="Move column down" title="Move down" :disabled="i === columns.length - 1" @click="moveRow(columns, r, 1)"><Icon name="down" /></button>
              </template>
              <button v-if="r.value.editable && !r.value.primaryKey" type="button" class="kd-ib" :aria-label="`${r.deleted ? 'Restore' : 'Remove'} ${r.value.name || 'column'}`" :title="r.deleted ? 'Restore' : 'Remove'" @click="toggleRemoved(columns, r)"><Icon :name="r.deleted ? 'refresh' : 'trash'" /></button>
              <span v-else class="st-lock" role="img" aria-label="Protected" :title="r.value.primaryKey ? 'Primary key columns are not removed here' : 'This column uses options that would be lost here'"><Icon name="lock" /></span>
            </td>
          </tr>
        </tbody>
      </table>
      <StructureKeys :indexes="indexes" :foreign-keys="foreignKeys" :primary="primary" :kind="conn?.kind" :referenced-by="info?.referencedBy ?? []" />
    </div>
    <StructureDdl v-if="base && changes" ref="ddl" :changes="changes" :statements="preview" :problem="previewError" :hint="hint" :kind="conn?.kind" :laravel="projects.length > 0" :busy="busy"
      @discard="reset(base)" @migrate="startMigration" @apply="apply" />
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
