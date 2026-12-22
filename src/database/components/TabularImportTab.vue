<script setup lang="ts">
// Import CSV atau Excel ke tabel (KD-S5): pratinjau dengan pemetaan kolom,
// sel yang salah ditandai, lalu semua baris ditulis dalam satu transaksi.
import { computed, ref } from 'vue'
import { open, save } from '@tauri-apps/plugin-dialog'
import { asDbError, dbStructure, dbTabularApply, dbTabularErrors, dbTabularPreview, type ImportOptions, type ImportReview } from '../api'
import { errorMessage, tableName } from '../databaseTools'
import Icon from './Icon.vue'
import TargetNotice from './TargetNotice.vue'
import { confirm, tabCommands, tableTabId, toast, withWriteLock, type Tab } from '../store'

const props = defineProps<{ tab: Tab }>()
const target = props.tab.toolSource!
const table = props.tab.table!
const options = ref<ImportOptions>({ path: '', sheet: null, header: true, dateFormat: 'iso', decimalFormat: 'dot', mapping: [] })
const review = ref<ImportReview | null>(null)
const columns = ref<string[]>([])
const skipInvalid = ref(true)
const busy = ref(false)
const error = ref('')
const rowsText = (n: number) => `${n.toLocaleString('en-US')} row${n === 1 ? '' : 's'}`
const total = computed(() => (review.value ? review.value.valid + review.value.invalid : 0))
const bad = computed(() => new Map(review.value?.issues.map((issue) => [issue.row, issue.column])))
const blocked = computed(() => !!review.value?.invalid && !skipInvalid.value)

async function validate(resetMapping = false): Promise<void> {
  if (!options.value.path || busy.value) return
  if (resetMapping) options.value.mapping = []
  busy.value = true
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
      toast('Saved the rows with errors.')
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
    if (!await confirm({ title: `Import into ${table.name}?`, body: `Insert ${rowsText(result.valid)} into ${tableName(table)}?${result.invalid ? ` ${rowsText(result.invalid)} with errors will be skipped.` : ''}`, action: `Import ${rowsText(result.valid)}` })) return
    const count = await withWriteLock(target.connectionId,
      () => dbTabularApply(target, table, options.value, result.fingerprint, skipInvalid.value))
    if (count != null) {
      toast(`Imported ${rowsText(count)}.`)
      tabCommands.get(tableTabId(target.connectionId, table))?.refresh?.()
      review.value = null
    }
  } catch (e) { error.value = errorMessage(asDbError(e)) }
  finally { busy.value = false }
}
</script>

<template>
  <section class="bd-work">
    <TargetNotice :target="target" />
    <div class="bd-body">
      <fieldset class="bd-form im-set" :disabled="busy">
        <div class="kd-f wide">
          <label for="im-file">File</label>
          <div class="kd-row"><input id="im-file" class="kd-input mono" type="text" readonly :value="options.path" :title="options.path" placeholder="CSV or Excel (.xlsx)" />
            <button type="button" class="kd-btn" :class="{ pri: !options.path }" @click="choose"><Icon name="file" />Choose…</button></div>
        </div>
        <template v-if="options.path">
          <div v-if="review?.sheets.length" class="kd-f"><label for="im-sheet">Sheet</label>
            <select id="im-sheet" v-model="options.sheet" class="kd-input" @change="validate(true)"><option v-for="sheet in review.sheets" :key="sheet" :value="sheet">{{ sheet }}{{ sheet === review.sheet ? ` (${total.toLocaleString('en-US')})` : '' }}</option></select></div>
          <div class="kd-f"><label for="im-date">Date format</label>
            <select id="im-date" v-model="options.dateFormat" class="kd-input" @change="validate()"><option value="iso">YYYY-MM-DD</option><option value="dmy">DD/MM/YYYY</option><option value="mdy">MM/DD/YYYY</option></select></div>
          <div class="kd-f"><label for="im-dec">Decimal</label>
            <select id="im-dec" v-model="options.decimalFormat" class="kd-input" @change="validate()"><option value="dot">1,234.56</option><option value="comma">1.234,56</option></select></div>
          <div class="im-head"><label class="kd-check"><input v-model="options.header" type="checkbox" @change="validate(true)" />First row is the header</label>
            <span class="kd-help">Target: {{ target.database }}.{{ tableName(table) }}. Columns are matched by name; change any below.</span></div>
        </template>
      </fieldset>
      <p v-if="busy" class="kd-help kd-row" role="status"><span class="kd-spin" aria-hidden="true"></span>{{ review ? 'Working…' : 'Reading the file…' }}</p>
      <p v-if="error" class="kd-res err im-err" role="alert">{{ error }}</p>
      <p v-if="!options.path" class="kd-help">Choose a file to preview its rows. Nothing is written until you import.</p>
      <template v-if="review">
        <div class="bd-table">
          <table class="bd-grid">
            <thead><tr><th class="rn">row</th><th v-for="(header, i) in review.headers" :key="i" :class="{ skip: !options.mapping[i] }">
              {{ header || `Column ${i + 1}` }}
              <select v-model="options.mapping[i]" class="kd-input" :aria-label="`Destination for ${header || `column ${i + 1}`}`" :disabled="busy" @change="validate()">
                <option :value="null">Skip column</option>
                <option v-for="name in columns" :key="name" :disabled="options.mapping.includes(name) && options.mapping[i] !== name">{{ name }}</option>
              </select>
            </th></tr></thead>
            <tbody><tr v-for="row in review.sample" :key="row.row" :class="{ 'bad-row': bad.has(row.row) }">
              <td class="rn">{{ row.row }}</td><td v-for="(value, i) in row.values" :key="i" :class="{ skip: !options.mapping[i], bad: bad.get(row.row) === i }">{{ value }}</td>
            </tr></tbody>
          </table>
        </div>
        <p v-if="total > review.sample.length" class="kd-help">Showing the first {{ rowsText(review.sample.length) }} of {{ total.toLocaleString('en-US') }}. All of them were checked.</p>
        <div v-if="review.invalid" class="bd-issues">
          <Icon name="warn" :size="16" />
          <div class="tx"><b>{{ review.invalid.toLocaleString('en-US') }} of {{ rowsText(total) }} {{ review.invalid === 1 ? 'has' : 'have' }} errors</b>
            <ul tabindex="0" aria-label="Rows with errors"><li v-for="issue in review.issues" :key="issue.row">Row {{ issue.row }}: {{ issue.message }}</li></ul></div>
          <div class="kd-seg" role="radiogroup" aria-label="Rows with errors">
            <button type="button" role="radio" :aria-checked="skipInvalid" :disabled="busy" @click="skipInvalid = true">Skip those rows</button>
            <button type="button" role="radio" :aria-checked="!skipInvalid" :disabled="busy" @click="skipInvalid = false">Stop import</button>
          </div>
        </div>
      </template>
    </div>
    <footer v-if="review" class="bd-bar foot">
      <span class="kd-help">{{ blocked ? 'Fix the file and choose it again, or skip the rows with errors.' : 'All rows are written in one transaction. If one fails, none are kept.' }}</span>
      <span class="kd-sp"></span>
      <button v-if="review.invalid" type="button" class="kd-btn sm" :disabled="busy" @click="download"><Icon name="export" />Download error rows</button>
      <button type="button" class="kd-btn sm pri" :disabled="busy || !review.valid || blocked" @click="run"><Icon name="import" />Import {{ rowsText(review.valid) }}</button>
    </footer>
  </section>
</template>

<style scoped>
.im-set { border: 0; margin: 0; padding: 0; min-width: 0; }
.im-head { flex: 1 0 100%; display: flex; align-items: center; flex-wrap: wrap; gap: 6px 12px; }
.im-head .kd-check { align-items: center; }
.im-head .kd-check input { margin: 0; }
.im-err { white-space: pre-line; }
</style>
