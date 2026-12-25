<script setup lang="ts">
// Database export (KD-S5): satu database menjadi file .sql.
import { ref } from 'vue'
import { save } from '@tauri-apps/plugin-dialog'
import { asDbError, dbDatabaseDump, type DatabaseTarget, type DumpMode, type DumpResult } from '../api'
import { errorMessage } from '../databaseTools'
import type { Tab } from '../store'
import DatabasePicker from './DatabasePicker.vue'
import Icon from './Icon.vue'

const MODES: { id: DumpMode; label: string; help: string }[] = [
  { id: 'both', label: 'Structure and data', help: 'CREATE statements, then the rows as INSERT.' },
  { id: 'structure', label: 'Structure', help: 'CREATE statements only, no rows.' },
  { id: 'data', label: 'Data', help: 'INSERT statements only. The tables must exist where you run the file.' },
]

const props = defineProps<{ tab: Tab }>()
const source = ref<DatabaseTarget | null>(props.tab.toolSource ?? null)
const mode = ref<DumpMode>('both')
const busy = ref(false)
const error = ref('')
const result = ref<DumpResult | null>(null)

async function run(): Promise<void> {
  if (!source.value || busy.value) return
  const target = source.value
  const selectedMode = mode.value
  busy.value = true
  error.value = ''
  result.value = null
  try {
    const path = await save({ defaultPath: `${target.database}.sql`, filters: [{ name: 'SQL', extensions: ['sql'] }] })
    if (path) result.value = await dbDatabaseDump(target, path, selectedMode)
  } catch (e) { error.value = errorMessage(asDbError(e)) }
  finally { busy.value = false }
}
</script>

<template>
  <section class="bd-work">
    <header class="bd-bar"><DatabasePicker v-model="source" label="Export" :disabled="busy" /></header>
    <div class="bd-body">
      <div class="kd-f">
        <span id="dump-mode" class="lb">Include</span>
        <div><div class="kd-seg" role="radiogroup" aria-labelledby="dump-mode">
          <button v-for="m in MODES" :key="m.id" type="button" role="radio" :aria-checked="mode === m.id" :disabled="busy" @click="mode = m.id">{{ m.label }}</button>
        </div></div>
        <span class="kd-help">{{ MODES.find((m) => m.id === mode)?.help }}</span>
      </div>
      <p v-if="busy" class="kd-help kd-row" role="status"><span class="kd-spin" aria-hidden="true"></span>Exporting {{ source?.database }}…</p>
      <p v-else-if="result" class="kd-res ok" role="status">Exported {{ result.tables.toLocaleString('en-US') }} tables and {{ result.rows.toLocaleString('en-US') }} rows.</p>
      <div v-if="result?.skipped.length" class="kd-res du-skip" role="status">
        <p>{{ result.skipped.length === 1 ? 'One item is' : `${result.skipped.length.toLocaleString('en-US')} items are` }} not fully in the file:</p>
        <ul><li v-for="item in result.skipped" :key="item">{{ item }}</li></ul>
      </div>
      <p v-if="error" class="kd-res err du-err" role="alert">{{ error }}</p>
      <div><button type="button" class="kd-btn pri" :disabled="!source || busy" @click="run"><Icon name="export" />Export to .sql…</button></div>
    </div>
  </section>
</template>

<style scoped>
.du-err { white-space: pre-line; }
.du-skip { display: block; max-height: 240px; overflow: auto; }
.du-skip p, .du-skip ul { margin: 0; }
.du-skip ul { padding-left: 18px; }
</style>
