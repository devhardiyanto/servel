<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { asDbError, dbSchemaDiff, dbSchemaSyncApply, dbSchemaSyncPreview, type DatabaseTarget, type SchemaDifference, type SqlReview } from '../api'
import { databasePair,errorMessage,tableName } from '../databaseTools'
import { connById, confirm, refreshConnection, toast, withWriteLock, type Tab } from '../store'
import { invalidateCompletion } from '../queryState'
import DatabasePicker from './DatabasePicker.vue'
import SyncSql from './SyncSql.vue'

const props=defineProps<{tab:Tab}>()
const source=ref<DatabaseTarget|null>(props.tab.toolSource ?? null)
const target=ref<DatabaseTarget|null>(props.tab.toolTarget ?? null)
const rows=ref<SchemaDifference[]|null>(null)
const checked=ref<string[]>([])
const selected=ref('')
const plan=ref<SqlReview|null>(null)
const busy=ref(false)
const error=ref('')
const input=computed(() => databasePair(source.value,target.value))
const destination=computed(() => connById(target.value?.connectionId))
const active=computed(() => rows.value?.find((entry) => entry.id===selected.value))

watch(input,() => { rows.value=null; checked.value=[]; plan.value=null; error.value='' })
watch(checked,() => { plan.value=null })

async function compare(): Promise<void> {
  if (!input.value || busy.value) return
  busy.value=true
  error.value=''
  plan.value=null
  try {
    const diff=await dbSchemaDiff(input.value)
    rows.value=diff
    checked.value=diff.filter((row) => !row.blocked && (row.status==='added' || row.status==='changed' &&
      !row.columns.some((c) => c.status==='removed') && !row.details.some((s) => s.endsWith(': drop')))).map((row) => row.id)
    selected.value=diff.find((row) => row.status!=='same')?.id ?? diff[0]?.id ?? ''
  } catch (e) { error.value=errorMessage(asDbError(e)) }
  finally { busy.value=false }
}

async function preview(): Promise<void> {
  if (!input.value || busy.value || !checked.value.length) return
  busy.value=true
  error.value=''
  try { plan.value=await dbSchemaSyncPreview(input.value,checked.value) }
  catch (e) { error.value=errorMessage(asDbError(e)) }
  finally { busy.value=false }
}

async function run(): Promise<void> {
  const pair=input.value
  const review=plan.value
  if (!pair || !review || busy.value) return
  const ids=[...checked.value]
  const drops=rows.value?.some((row) => ids.includes(row.id) && row.status==='removed')
  const ok=await confirm({ title:`Synchronize ${pair.target.database}?`,
    body: drops ? 'This plan drops selected target objects and can delete their data.' : 'Apply the reviewed statements to the target database.',
    action:'Run sync SQL', danger:!!drops || !!destination.value?.production })
  if (!ok) return
  busy.value=true
  error.value=''
  try {
    const result=await withWriteLock(pair.target.connectionId,() => dbSchemaSyncApply(pair,ids,review.fingerprint))
    if (result===null) return
    invalidateCompletion(pair.target.connectionId)
    void refreshConnection(pair.target.connectionId)
    toast(`Applied ${result} schema statements.`)
    busy.value=false
    await compare()
  } catch (e) { error.value=errorMessage(asDbError(e)); plan.value=null }
  finally { busy.value=false }
}

const columnLabel=(column:SchemaDifference['columns'][number]['source']) => column ?
  column.dataType + (column.nullable ? ' NULL' : ' NOT NULL') + (column.default===null ? '' : ' DEFAULT ' + column.default) : 'Missing'
</script>

<template>
  <section class="bd-work">
    <header class="dq-toolbar"><strong>Schema diff</strong><span class="kd-sp"></span>
      <button class="kd-btn sm pri" type="button" :disabled="!input || busy" @click="compare">Compare</button>
    </header>
    <div class="bd-pickers"><DatabasePicker v-model="source" label="Source" :disabled="busy" /><DatabasePicker v-model="target" label="Target" :disabled="busy" /></div>
    <p v-if="destination?.production" class="dq-notice" role="status">Production target. Writes require unlock.</p>
    <p v-if="destination?.kind==='mysql' || destination?.kind==='mariadb'" class="dq-summary">MySQL and MariaDB commit DDL separately. Earlier statements can remain applied after an error.</p>
    <p v-if="error" class="dq-notice" role="alert">{{ error }}</p>
    <p v-if="busy" class="dq-summary" role="status">Working…</p>
    <p v-if="!rows && !busy" class="dq-summary">Choose two databases to compare their objects.</p>
    <p v-else-if="rows && !rows.length" class="dq-summary">No tables, views, or routines found.</p>
    <div v-else-if="rows?.length" class="bd-split">
      <aside aria-label="Object differences">
        <div v-for="kind in ['table','view','routine']" :key="kind">
          <h3 v-if="rows.some((row) => row.object.kind===kind)">{{ kind === 'table' ? 'Tables' : kind === 'view' ? 'Views' : 'Routines' }}</h3>
          <div v-for="row in rows.filter((row) => row.object.kind===kind)" :key="row.id" class="bd-object">
            <input v-model="checked" type="checkbox" :value="row.id" :disabled="busy || !!row.blocked || row.status==='same'" :aria-label="`Synchronize ${tableName(row.object)}`">
            <button class="kd-btn quiet sm" type="button" :aria-pressed="selected===row.id" @click="selected=row.id">{{ tableName(row.object) }}</button>
            <span class="kd-tag" :class="{err:row.status==='removed',warn:row.status==='changed'}">{{ row.status }}</span>
          </div>
        </div>
      </aside>
      <div v-if="active" class="bd-scroll">
        <div class="dq-toolbar"><strong>{{ tableName(active.object) }}</strong><span>{{ active.status }}</span></div>
        <p v-if="active.blocked" class="dq-notice">{{ active.blocked }}</p>
        <table v-if="active.columns.length" class="bd-grid">
          <thead><tr><th>Column</th><th>Source</th><th>Target</th><th>Mapped type</th><th>Change</th></tr></thead>
          <tbody><tr v-for="c in active.columns" :key="c.name"><td>{{ c.name }}</td><td>{{ columnLabel(c.source) }}</td>
            <td>{{ columnLabel(c.target) }}</td><td>{{ c.mappedType ?? 'Review' }}</td><td>{{ c.status }}</td></tr></tbody>
        </table>
        <ul v-if="active.details.length"><li v-for="detail in active.details" :key="detail">{{ detail }}</li></ul>
      </div>
    </div>
    <div v-if="rows?.length" class="dq-toolbar"><span>Removed objects start unchecked.</span><span class="kd-sp"></span>
      <button class="kd-btn sm" type="button" :disabled="busy || !checked.length" @click="preview">Preview {{ checked.length }} selected</button>
    </div>
    <SyncSql v-if="plan && target" :plan="plan" :target="target" :busy="busy" @run="run" />
  </section>
</template>
