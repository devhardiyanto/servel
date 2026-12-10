<script setup lang="ts">
import { computed, ref } from 'vue'
import { open, save } from '@tauri-apps/plugin-dialog'
import { asDbError, dbStructure, dbTabularApply, dbTabularErrors, dbTabularPreview, type ImportOptions, type ImportReview } from '../api'
import { errorMessage, tableName } from '../databaseTools'
import { confirm, connById, tabCommands, tableTabId, toast, withWriteLock, type Tab } from '../store'

const props = defineProps<{ tab: Tab }>()
const target = props.tab.toolSource!
const table = props.tab.table!
const production = computed(() => connById(target.connectionId)?.production)
const options = ref<ImportOptions>({ path: '', sheet: null, header: true, dateFormat: 'iso', decimalFormat: 'dot', mapping: [] })
const review = ref<ImportReview | null>(null)
const columns = ref<string[]>([])
const skipInvalid = ref(false)
const busy = ref(false)
const error = ref('')

async function validate(resetMapping = false): Promise<void> {
  if (!options.value.path || busy.value) return
  if (resetMapping) options.value.mapping = []
  busy.value = true
  skipInvalid.value = false
  error.value = ''
  try {
    if (!columns.value.length) {
      columns.value = (await dbStructure(target.connectionId, table)).columns.map((column) => column.name)
    }
    const result = await dbTabularPreview(target, table, options.value)
    options.value.sheet = result.sheet
    options.value.mapping = [...result.mapping]
    review.value = result
  } catch (e) {
    review.value = null
    error.value = errorMessage(asDbError(e))
  } finally { busy.value = false }
}

async function choose(): Promise<void> {
  try {
    const picked = await open({ multiple: false, filters: [{ name: 'CSV or Excel', extensions: ['csv', 'xlsx'] }] })
    if (typeof picked !== 'string') return
    options.value.path = picked
    options.value.sheet = null
    review.value = null
    await validate(true)
  } catch (e) { error.value = errorMessage(asDbError(e)) }
}

async function download(): Promise<void> {
  busy.value = true
  try {
    const path = await save({ defaultPath: 'import-errors.csv', filters: [{ name: 'CSV', extensions: ['csv'] }] })
    if (path) {
      await dbTabularErrors(target, table, options.value, path)
      toast('Failing rows exported.')
    }
  } catch (e) { error.value = errorMessage(asDbError(e)) }
  finally { busy.value = false }
}

async function run(): Promise<void> {
  const result = review.value
  if (!result?.valid || (result.invalid && !skipInvalid.value)) return
  busy.value = true
  error.value = ''
  try {
    if (!await confirm({ title: 'Import rows', body: `Insert ${result.valid} rows into ${tableName(table)}?`, action: 'Import rows' })) return
    const count = await withWriteLock(target.connectionId,
      () => dbTabularApply(target, table, options.value, result.fingerprint, skipInvalid.value))
    if (count != null) {
      toast(`Imported ${count} rows.`)
      tabCommands.get(tableTabId(target.connectionId, table))?.refresh?.()
      review.value = null
    }
  } catch (e) { error.value = errorMessage(asDbError(e)) }
  finally { busy.value = false }
}
</script>

<template>
  <section class="bd-work">
    <h2>Import CSV / Excel into {{ tableName(table) }}</h2>
    <div v-if="production" class="dq-notice">Production target. Writes require unlocking this connection.</div>
    <div class="bd-fields">
      <button type="button" class="kd-btn sm" :disabled="busy" @click="choose">Choose file…</button>
      <span>{{ options.path || 'No file selected' }}</span>
    </div>
    <fieldset v-if="options.path" class="bd-fields bd-options" :disabled="busy">
      <label v-if="review?.sheets.length">Sheet
        <select v-model="options.sheet" class="kd-input" @change="validate(true)">
          <option v-for="sheet in review.sheets" :key="sheet">{{ sheet }}</option>
        </select>
      </label>
      <label><input v-model="options.header" type="checkbox" @change="validate(true)" /> First row contains headers</label>
      <label>Date format
        <select v-model="options.dateFormat" class="kd-input" @change="validate()">
          <option value="iso">YYYY-MM-DD</option><option value="dmy">DD/MM/YYYY</option><option value="mdy">MM/DD/YYYY</option>
        </select>
      </label>
      <label>Decimal separator
        <select v-model="options.decimalFormat" class="kd-input" @change="validate()">
          <option value="dot">Period</option><option value="comma">Comma</option>
        </select>
      </label>
      <button type="button" class="kd-btn sm" @click="validate()">Validate</button>
    </fieldset>
    <p v-if="busy" role="status">Working…</p>
    <div v-if="error" class="dq-notice" role="alert">{{ error }}</div>
    <template v-if="review">
      <div class="bd-scroll">
        <table class="bd-grid">
          <thead><tr><th>Row</th><th v-for="(header, i) in review.headers" :key="i">
            {{ header }}
            <select v-model="options.mapping[i]" class="kd-input" :aria-label="`Destination for ${header}`" :disabled="busy" @change="validate()">
              <option :value="null">Skip column</option>
              <option v-for="name in columns" :key="name" :disabled="options.mapping.includes(name) && options.mapping[i] !== name">{{ name }}</option>
            </select>
          </th></tr></thead>
          <tbody><tr v-for="row in review.sample" :key="row.row">
            <td>{{ row.row }}</td><td v-for="(value, i) in row.values" :key="i">{{ value }}</td>
          </tr></tbody>
        </table>
      </div>
      <p role="status">{{ review.valid }} valid · {{ review.invalid }} invalid</p>
      <div v-if="review.invalid" class="dq-notice">
        <ul><li v-for="issue in review.issues" :key="issue.row">Row {{ issue.row }}: {{ issue.message }}</li></ul>
        <label><input v-model="skipInvalid" type="checkbox" :disabled="busy" /> Skip those rows</label>
        <button type="button" class="kd-btn sm" :disabled="busy" @click="download">Download failing rows…</button>
      </div>
      <div><button type="button" class="kd-btn sm pri" :disabled="busy || !review.valid || (!!review.invalid && !skipInvalid)" @click="run">Import rows</button></div>
    </template>
  </section>
</template>
