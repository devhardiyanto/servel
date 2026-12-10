<script setup lang="ts">
import { computed, ref } from 'vue'
import { save } from '@tauri-apps/plugin-dialog'
import { asDbError, dbQueryFileSave, type DatabaseTarget, type SqlReview } from '../api'
import { copyText, openQueryTab, toast } from '../store'

const props=defineProps<{ plan:SqlReview; target:DatabaseTarget; busy?:boolean }>()
const emit=defineEmits<{ run:[] }>()
const saving=ref(false)
const sql=computed(() => props.plan.statements.map((s) => s.trimEnd().replace(/;$/,'')+';').join('\n\n'))

async function saveSql(): Promise<void> {
  saving.value=true
  try {
    const path=await save({title:'Save sync SQL',defaultPath:'database-sync.sql',filters:[{name:'SQL',extensions:['sql']}]})
    if (!path) return
    await dbQueryFileSave(path,sql.value)
    toast('Saved sync SQL.')
  } catch (e) { toast(asDbError(e).message) }
  finally { saving.value=false }
}
</script>

<template>
  <section class="bd-sql" aria-label="Sync SQL">
    <header class="dq-toolbar"><strong>Sync SQL</strong><span>{{ plan.statements.length }} statements</span><span class="kd-sp"></span>
      <button class="kd-btn sm" type="button" :disabled="busy || !sql" @click="copyText(sql)">Copy</button>
      <button class="kd-btn sm" type="button" :disabled="saving || busy || !sql" @click="saveSql">Save as .sql</button>
      <button class="kd-btn sm" type="button" :disabled="busy || !sql" @click="openQueryTab(sql,target.connectionId,target.database)">Open in query tab</button>
      <button class="kd-btn sm pri" type="button" :disabled="busy || !sql" @click="emit('run')">Run on target</button>
    </header>
    <pre v-if="sql" tabindex="0" aria-label="Reviewed SQL">{{ sql }}</pre>
    <p v-else class="dq-summary">No changes to synchronize.</p>
  </section>
</template>
