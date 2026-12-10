<script setup lang="ts">
import { ref } from 'vue'
import { save } from '@tauri-apps/plugin-dialog'
import { asDbError, dbDatabaseDump, type DatabaseTarget, type DumpMode, type DumpResult } from '../api'
import { errorMessage } from '../databaseTools'
import type { Tab } from '../store'
import DatabasePicker from './DatabasePicker.vue'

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
    <h2>Database export</h2>
    <div class="bd-fields"><DatabasePicker v-model="source" label="Source" :disabled="busy" /></div>
    <fieldset class="bd-fields bd-options" :disabled="busy">
      <legend>Include</legend>
      <label><input v-model="mode" type="radio" name="dump-mode" value="structure" /> Structure</label>
      <label><input v-model="mode" type="radio" name="dump-mode" value="data" /> Data</label>
      <label><input v-model="mode" type="radio" name="dump-mode" value="both" /> Structure and data</label>
    </fieldset>
    <div><button type="button" class="kd-btn pri sm" :disabled="!source || busy" @click="run">Export SQL…</button></div>
    <p v-if="busy" role="status">Exporting database…</p>
    <p v-else-if="result" role="status">Exported {{ result.tables }} tables and {{ result.rows }} rows.</p>
    <div v-if="error" class="dq-notice" role="alert">{{ error }}</div>
  </section>
</template>
