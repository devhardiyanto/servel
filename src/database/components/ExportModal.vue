<script setup lang="ts">
// Export data tabel (KD-D4): CSV, JSON, Markdown, XLSX, atau INSERT; halaman
// ini, semua yang cocok dengan filter, atau baris terpilih, dengan kolom yang
// dipilih. Ke file (ditulis
// backend) atau ke clipboard.
import { computed, reactive, ref } from 'vue'
import { save as saveDialog } from '@tauri-apps/plugin-dialog'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import Modal from './Modal.vue'
import { asDbError, dbExport, dbQueryExport, type CellValue, type Column, type DbKind, type ExportFormat, type RowsQuery, type TableRef } from '../api'
import { formatBytes } from '../cells'
import { CSV_DEFAULTS, fileExtension, formatPage, hasPartialValues, validDelimiter } from '../exportText'
import { pagingRisk } from '../exportColumns'
import { copyText, toast } from '../store'
import { useExportColumns } from '../useExportColumns'
import ExportColumnPicker from './ExportColumnPicker.vue'

/** `selected`: indeks baris halaman yang terpilih di grid. */
const props = defineProps<{ connId: string; kind: DbKind; table: TableRef; query?: RowsQuery; resultKey?: string; columns: Column[]; hidden?: string[]; rows: CellValue[][]; marks?: string[]; total: number | null; selected?: number[] }>()
const emit = defineEmits<{ close: [] }>()

const format = ref<ExportFormat>('csv')
const cols = useExportColumns(props, format)
const { picked: pickedColumns, pickedNames } = cols
const picked = computed(() => props.selected ?? [])
const scope = ref<'page' | 'all' | 'selected'>(picked.value.length > 1 ? 'selected' : 'all')
const path = ref('')
const busy = ref(false)
const error = ref('')

const FORMATS: { id: ExportFormat; label: string }[] = [
  { id: 'csv', label: 'CSV' }, { id: 'json', label: 'JSON' }, { id: 'markdown', label: 'Markdown' }, { id: 'xlsx', label: 'XLSX' }, { id: 'insert', label: 'INSERT' },
]
const csv = reactive({ ...CSV_DEFAULTS })
const DELIMITERS = [{ value: ',', label: 'Comma (,)' }, { value: ';', label: 'Semicolon (;)' }, { value: '\t', label: 'Tab' }, { value: '|', label: 'Pipe (|)' }]
const ownDelimiter = ref(false)
const badDelimiter = computed(() => format.value === 'csv' && !validDelimiter(csv.delimiter))

function pickDelimiter(value: string): void {
  ownDelimiter.value = value === 'other'
  csv.delimiter = ownDelimiter.value ? '' : value
}
const count = computed(() => (scope.value === 'page' ? props.rows.length : scope.value === 'selected' ? picked.value.length : props.total))
const shown = computed(() => (scope.value === 'selected' ? picked.value.map((i) => props.rows[i]).filter((r) => r !== undefined) : props.rows))
const countText = computed(() => (count.value === null ? 'all matching rows' : `${count.value.toLocaleString('en-US')} row${count.value === 1 ? '' : 's'}`))

const blocked = computed(() => badDelimiter.value || !pickedColumns.value.length)
const risk = computed(() => (props.query && scope.value === 'all' ? pagingRisk(props.columns, props.total) : null))

async function choose(): Promise<void> {
  const ext = fileExtension(format.value)
  const p = await saveDialog({ title: `Export ${props.table.name}`, defaultPath: path.value || `${props.table.name}.${ext}`, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] })
  if (p) path.value = p
}

async function run(): Promise<void> {
  if (blocked.value) return
  if (!path.value) await choose()
  if (!path.value) return
  busy.value = true
  error.value = ''
  try {
    if (props.resultKey) {
      await dbQueryExport(props.resultKey, path.value, format.value, props.table.name, scope.value === 'selected' ? picked.value : null, { ...csv }, pickedColumns.value)
      emit('close')
      toast('Exported ' + countText.value + ' to ' + path.value + '.')
      return
    }
    if (!props.query) return
    const marks = scope.value === 'all' ? undefined : scope.value === 'selected' ? picked.value.map((i) => props.marks?.[i] ?? '') : props.marks
    const r = await dbExport(props.connId, props.table, { format: format.value, scope: scope.value === 'all' ? 'all' : 'page', query: props.query, path: path.value, marks, csv: { ...csv }, columns: pickedNames.value })
    emit('close')
    toast(`Exported ${r.rows.toLocaleString('en-US')} rows (${formatBytes(r.bytes)}) to ${r.path}.${r.stable ? '' : ' The table has no primary key, so check the row count.'}`, { label: 'Show in folder', run: () => void revealItemInDir(r.path).catch(() => toast("Couldn't open the folder.")) })
  } catch (e) {
    error.value = asDbError(e).message
  } finally {
    busy.value = false
  }
}

function copy(): void {
  const at = pickedColumns.value
  const quote = props.kind === 'mysql' || props.kind === 'mariadb' ? '`' : '"'
  const text = formatPage(format.value, props.table.name, at.map((i) => props.columns[i]), shown.value.map((r) => at.map((i) => r[i])), quote, csv)
  void copyText(text, `Copied ${shown.value.length} rows as ${FORMATS.find((f) => f.id === format.value)?.label}.`)
}
</script>

<template>
  <Modal :title="`Export ${table.name}`" width="560px" @close="emit('close')">
    <div class="kd-dbody">
      <div class="kd-f">
        <span id="ex-fmt" class="lb">Format</span>
        <div class="kd-seg" role="radiogroup" aria-labelledby="ex-fmt">
          <button v-for="f in FORMATS" :key="f.id" type="button" role="radio" :aria-checked="format === f.id" @click="format = f.id; path = path.replace(/\.(csv|json|sql|md|xlsx)$/i, '.' + fileExtension(f.id))">{{ f.label }}</button>
        </div>
      </div>
      <div class="kd-f">
        <span id="ex-rows" class="lb">Rows</span>
        <div class="kd-seg" role="radiogroup" aria-labelledby="ex-rows">
          <button v-if="query" type="button" role="radio" :aria-checked="scope === 'page'" @click="scope = 'page'">This page ({{ rows.length.toLocaleString('en-US') }})</button>
          <button type="button" role="radio" :aria-checked="scope === 'all'" @click="scope = 'all'">All {{ query ? 'matching' : 'rows' }}{{ total !== null ? ` (${total.toLocaleString('en-US')})` : '' }}</button>
          <button type="button" role="radio" :aria-checked="scope === 'selected'" :disabled="!picked.length" title="Select rows in the grid with Ctrl or Shift" @click="scope = 'selected'">Selected ({{ picked.length.toLocaleString('en-US') }})</button>
        </div>
        <span v-if="query && scope !== 'selected'" class="kd-help">{{ query.filters.length ? 'Uses the WHERE and ORDER BY of the grid.' : 'Uses the ORDER BY of the grid. No filter is set.' }}</span>
        <span v-if="risk === 'unkeyed'" class="kd-help ex-warn">This table has no primary key, so an export this large can repeat or miss rows. Filter to 20,000 rows or fewer for a complete file.</span>
        <span v-else-if="risk === 'changes'" class="kd-help">Rows that other sessions add or delete during the export can be missed or repeated.</span>
      </div>
      <ExportColumnPicker :state="cols" />
      <div v-if="format === 'csv'" class="ex-csv">
        <div class="kd-f">
          <label for="ex-delim">Delimiter</label>
          <div class="kd-row">
            <select id="ex-delim" class="kd-input" :value="ownDelimiter ? 'other' : csv.delimiter" @change="pickDelimiter(($event.target as HTMLSelectElement).value)">
              <option v-for="d in DELIMITERS" :key="d.label" :value="d.value">{{ d.label }}</option>
              <option value="other">Other…</option>
            </select>
            <input v-if="ownDelimiter" v-model="csv.delimiter" class="kd-input mono ex-own" type="text" maxlength="1" aria-label="Delimiter character" :aria-invalid="badDelimiter" />
          </div>
          <span v-if="badDelimiter" class="kd-help ex-bad">Type one character. Quotes and line breaks are used by the format.</span>
        </div>
        <div class="kd-f">
          <label for="ex-null">NULL as</label>
          <input id="ex-null" v-model="csv.nullAs" class="kd-input mono" type="text" spellcheck="false" placeholder="(empty)" />
        </div>
      </div>
      <div class="kd-f">
        <label for="ex-path">File</label>
        <div class="kd-row">
          <input id="ex-path" v-model="path" class="kd-input mono" type="text" spellcheck="false" :placeholder="`${table.name}.${fileExtension(format)}`" />
          <button type="button" class="kd-btn" @click="choose">Choose…</button>
        </div>
      </div>
      <label v-if="format === 'csv'" class="kd-check"><input v-model="csv.header" type="checkbox" />Header row</label>
      <p v-if="hasPartialValues(rows)" class="kd-help">Long text and binary values are cut short on screen. The file gets the full values; Copy to clipboard gets what the grid shows.</p>
      <p v-if="error" class="kd-res err" role="alert">{{ error }}</p>
    </div>
    <template #foot>
      <button type="button" class="kd-btn" :disabled="!shown.length || format === 'xlsx' || blocked" :title="format === 'xlsx' ? 'XLSX can only be saved to a file' : scope === 'selected' ? 'Copies the selected rows' : 'Copies the rows on this page'" @click="copy">Copy {{ scope === 'selected' ? 'selected' : 'page' }} to clipboard</button>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn quiet" @click="emit('close')">Cancel</button>
      <button type="button" class="kd-btn pri" :disabled="busy || blocked" @click="run"><span v-if="busy" class="kd-spin" aria-hidden="true"></span>Export {{ countText }}</button>
    </template>
  </Modal>
</template>

<style scoped>
.ex-csv { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 12px; }
.ex-own { width: 44px; flex: none; text-align: center; }
.ex-bad { color: var(--red); }
.kd-help.ex-warn { color: var(--amber); }
@media (max-width: 560px) { .ex-csv { grid-template-columns: minmax(0, 1fr); } }
</style>
