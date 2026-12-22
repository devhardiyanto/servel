<script setup lang="ts">
// Bar Sync SQL (KD-S3, S4): SQL dibuat setelah Preview supaya backend tidak
// membaca ulang kedua database tiap kali centang berubah.
import { computed, ref } from 'vue'
import { save } from '@tauri-apps/plugin-dialog'
import { asDbError, dbQueryFileSave, type DatabaseTarget, type SqlReview } from '../api'
import { connById, copyText, openQueryTab, toast } from '../store'
import Icon from './Icon.vue'
import SqlCode from './SqlCode.vue'

const props = defineProps<{ plan: SqlReview | null; target: DatabaseTarget | null; note: string; ready: boolean; busy?: boolean }>()
const emit = defineEmits<{ preview: []; run: [] }>()
const saving = ref(false)
const sql = computed(() => (props.plan?.statements ?? []).map((s) => s.trimEnd().replace(/;$/, '') + ';').join('\n'))
const count = computed(() => {
  const n = props.plan?.statements.length ?? 0
  return `${n.toLocaleString('en-US')} statement${n === 1 ? '' : 's'}`
})
const targetName = computed(() => connById(props.target?.connectionId)?.name ?? 'target')

async function saveSql(): Promise<void> {
  saving.value = true
  try {
    const path = await save({ title: 'Save sync SQL', defaultPath: 'database-sync.sql', filters: [{ name: 'SQL', extensions: ['sql'] }] })
    if (!path) return
    await dbQueryFileSave(path, sql.value)
    toast('Saved sync SQL.')
  } catch (e) { toast(asDbError(e).message) }
  finally { saving.value = false }
}
</script>

<template>
  <section class="bd-sql" aria-label="Sync SQL">
    <header class="bd-bar">
      <strong>Sync SQL</strong><span class="kd-help">{{ plan ? `${count} · ` : '' }}{{ note }}</span><slot />
      <button v-if="!plan" class="kd-btn sm pri bd-acts" type="button" :disabled="busy || !ready" @click="emit('preview')">Preview SQL</button>
      <span v-else-if="target" class="bd-acts">
        <button class="kd-btn sm quiet" type="button" :disabled="busy || !sql" title="Copy SQL" @click="copyText(sql)"><Icon name="copy" /><span class="bl">Copy</span></button>
        <button class="kd-btn sm quiet" type="button" :disabled="saving || busy || !sql" title="Save as .sql" @click="saveSql"><Icon name="save" /><span class="bl">Save as .sql</span></button>
        <button class="kd-btn sm" type="button" :disabled="busy || !sql" @click="openQueryTab(sql, target.connectionId, target.database)"><Icon name="code" />Open in query tab</button>
        <button class="kd-btn sm danger" type="button" :disabled="busy || !sql" @click="emit('run')"><Icon name="play" />Run on {{ targetName }}</button>
      </span>
    </header>
    <SqlCode v-if="sql" :sql="sql" label="SQL to run on the target" />
    <p v-else-if="plan" class="bd-note">No changes to synchronize.</p>
  </section>
</template>

<style scoped>
.bd-sql { container-type: inline-size; }
@container (max-width: 960px) {
  .bl { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
}
</style>
