<script setup lang="ts">
// Export data tabel (KD-D4): CSV, JSON, Markdown, XLSX, atau INSERT; halaman
// ini, semua yang cocok dengan filter, atau baris terpilih. Ke file (ditulis
// backend) atau ke clipboard.
import { computed, ref } from 'vue'
import { save as saveDialog } from '@tauri-apps/plugin-dialog'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import Modal from './Modal.vue'
import { asDbError, dbExport, dbQueryExport, type CellValue, type Column, type DbKind, type ExportFormat, type RowsQuery, type TableRef } from '../api'
import { formatBytes } from '../cells'
import { fileExtension, formatPage, hasPartialValues } from '../exportText'
import { copyText, toast } from '../store'

/** `selected`: indeks baris halaman yang terpilih di grid. */
const props = defineProps<{ connId: string; kind: DbKind; table: TableRef; query?: RowsQuery; resultKey?: string; columns: Column[]; rows: CellValue[][]; total: number | null; selected?: number[] }>()
const emit = defineEmits<{ close: [] }>()

const format = ref<ExportFormat>('csv')
const picked = computed(() => props.selected ?? [])
const scope = ref<'page' | 'all' | 'selected'>(picked.value.length > 1 ? 'selected' : 'all')
const path = ref('')
const busy = ref(false)
const error = ref('')

const FORMATS: { id: ExportFormat; label: string }[] = [
  { id: 'csv', label: 'CSV' }, { id: 'json', label: 'JSON' }, { id: 'markdown', label: 'Markdown' }, { id: 'xlsx', label: 'XLSX' }, { id: 'insert', label: 'INSERT' },
]
const count = computed(() => (scope.value === 'page' ? props.rows.length : scope.value === 'selected' ? picked.value.length : props.total))
const shown = computed(() => (scope.value === 'selected' ? picked.value.map((i) => props.rows[i]).filter((r) => r !== undefined) : props.rows))
const countText = computed(() => (count.value === null ? 'all matching rows' : `${count.value.toLocaleString()} row${count.value === 1 ? '' : 's'}`))

async function choose(): Promise<void> {
  const ext = fileExtension(format.value)
  const p = await saveDialog({ title: `Export ${props.table.name}`, defaultPath: path.value || `${props.table.name}.${ext}`, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] })
  if (p) path.value = p
}

async function run(): Promise<void> {
  if (!path.value) await choose()
  if (!path.value) return
  busy.value = true
  error.value = ''
  try {
    if (props.resultKey) {
      await dbQueryExport(props.resultKey, path.value, format.value, props.table.name, scope.value === 'selected' ? picked.value : null)
      emit('close')
      toast('Exported ' + countText.value + ' to ' + path.value + '.')
      return
    }
    if (!props.query) return
    const selectedOnly = scope.value === 'selected'
    const r = await dbExport(props.connId, props.table, { format: format.value, scope: scope.value === 'all' ? 'all' : 'page', query: props.query, path: path.value, rows: selectedOnly ? picked.value : undefined })
    emit('close')
    toast(`Exported ${r.rows.toLocaleString()} rows (${formatBytes(r.bytes)}) to ${r.path}.`, { label: 'Show in folder', run: () => void revealItemInDir(r.path).catch(() => toast("Couldn't open the folder.")) })
  } catch (e) {
    error.value = asDbError(e).message
  } finally {
    busy.value = false
  }
}

function copy(): void {
  const text = formatPage(format.value, props.table.name, props.columns, shown.value, props.kind === 'postgres' ? '"' : '`')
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
          <button v-if="query" type="button" role="radio" :aria-checked="scope === 'page'" @click="scope = 'page'">This page ({{ rows.length.toLocaleString() }})</button>
          <button type="button" role="radio" :aria-checked="scope === 'all'" @click="scope = 'all'">All {{ query ? 'matching' : 'rows' }}{{ total !== null ? ` (${total.toLocaleString()})` : '' }}</button>
          <button type="button" role="radio" :aria-checked="scope === 'selected'" :disabled="!picked.length" title="Select rows in the grid with Ctrl or Shift" @click="scope = 'selected'">Selected ({{ picked.length.toLocaleString() }})</button>
        </div>
        <span v-if="query && scope !== 'selected'" class="kd-help">{{ query.filters.length ? 'Uses the WHERE and ORDER BY of the grid.' : 'Uses the ORDER BY of the grid. No filter is set.' }}</span>
      </div>
      <div class="kd-f">
        <label for="ex-path">File</label>
        <div class="kd-row">
          <input id="ex-path" v-model="path" class="kd-input mono" type="text" spellcheck="false" :placeholder="`${table.name}.${fileExtension(format)}`" />
          <button type="button" class="kd-btn" @click="choose">Choose…</button>
        </div>
      </div>
      <p v-if="hasPartialValues(rows)" class="kd-help">Long text and binary values are cut short on screen. The file gets the full values; Copy to clipboard gets what the grid shows.</p>
      <p v-if="error" class="kd-res err" role="alert">{{ error }}</p>
    </div>
    <template #foot>
      <button type="button" class="kd-btn" :disabled="!shown.length || format === 'xlsx'" :title="format === 'xlsx' ? 'XLSX can only be saved to a file' : scope === 'selected' ? 'Copies the selected rows' : 'Copies the rows on this page'" @click="copy">Copy {{ scope === 'selected' ? 'selected' : 'page' }} to clipboard</button>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn quiet" @click="emit('close')">Cancel</button>
      <button type="button" class="kd-btn pri" :disabled="busy" @click="run"><span v-if="busy" class="kd-spin" aria-hidden="true"></span>Export {{ countText }}</button>
    </template>
  </Modal>
</template>
