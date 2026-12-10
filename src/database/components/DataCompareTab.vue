<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { asDbError, dbDataCompare, dbDataSyncApply, dbDataSyncPreview, dbDatabaseTables, dbStructure,
  type DataCompareInput, type DataComparison, type DatabaseTarget, type Difference, type SchemaColumn, type SqlReview, type TableRef } from '../api'
import { cellText } from '../cells'
import { databasePair, differenceText, errorMessage, tableId, tableName } from '../databaseTools'
import { connById, confirm, openDatabaseTool, tabCommands, tableTabId, toast, withWriteLock, type Tab } from '../store'
import DatabasePicker from './DatabasePicker.vue'
import SyncSql from './SyncSql.vue'

const props=defineProps<{tab:Tab}>()
const source=ref<DatabaseTarget|null>(props.tab.toolSource ?? null)
const target=ref<DatabaseTarget|null>(props.tab.toolTarget ?? null)
const sourceTables=ref<TableRef[]>([])
const targetTables=ref<TableRef[]>([])
const sourceId=ref('')
const targetId=ref('')
const sourceColumns=ref<SchemaColumn[]>([])
const targetColumns=ref<SchemaColumn[]>([])
const sourceKey=ref('')
const targetKey=ref('')
const result=ref<DataComparison|null>(null)
const plan=ref<SqlReview|null>(null)
const filter=ref<Difference|'all'>('all')
const visible=ref(100)
const busy=ref(false)
const leftLoading=ref(false)
const rightLoading=ref(false)
const leftError=ref('')
const rightError=ref('')
const error=ref('')
const remove=ref(false)
const pair=computed(() => databasePair(source.value,target.value))
const srcTable=computed(() => sourceTables.value.find((t) => tableId(t)===sourceId.value))
const dstTable=computed(() => targetTables.value.find((t) => tableId(t)===targetId.value))
const input=computed<DataCompareInput|null>(() => pair.value && srcTable.value && dstTable.value && sourceKey.value && targetKey.value ?
  {pair:pair.value,tables:{source:srcTable.value,target:dstTable.value},sourceKey:sourceKey.value,targetKey:targetKey.value} : null)
const rows=computed(() => (result.value?.rows ?? []).filter((r) => filter.value==='all' || r.status===filter.value))
const stats=computed(() => result.value ? [
  {id:'added' as const,label:'Only in source',value:result.value.sourceOnly},
  {id:'removed' as const,label:'Only in target',value:result.value.targetOnly},
  {id:'changed' as const,label:'Different',value:result.value.different},
  {id:'same' as const,label:'Same',value:result.value.same},
] : [])

let l=0
let r=0
watch(source,async (value) => {
  const seq=++l
  sourceTables.value=[]; sourceId.value=''; sourceColumns.value=[]; sourceKey.value=''; leftError.value=''
  leftLoading.value=!!value
  try {
    if (!value) return
    const list=await dbDatabaseTables(value)
    if (seq!==l) return
    sourceTables.value=list
    const preferred=props.tab.table
    if (preferred && list.some((t) => tableId(t)===tableId(preferred))) sourceId.value=tableId(preferred)
  } catch (e) { if (seq===l) leftError.value=errorMessage(asDbError(e)) }
  finally { if (seq===l) leftLoading.value=false }
},{ immediate:true })
watch(target,async (value) => {
  const seq=++r
  targetTables.value=[]; targetId.value=''; targetColumns.value=[]; targetKey.value=''; rightError.value=''
  rightLoading.value=!!value
  try {
    if (!value) return
    const list=await dbDatabaseTables(value)
    if (seq!==r) return
    targetTables.value=list
    if (srcTable.value && list.some((t) => tableId(t)===sourceId.value)) targetId.value=sourceId.value
  } catch (e) { if (seq===r) rightError.value=errorMessage(asDbError(e)) }
  finally { if (seq===r) rightLoading.value=false }
},{ immediate:true })

watch(srcTable,async (table) => {
  sourceColumns.value=[]; sourceKey.value=''
  if (!table || !source.value) return
  if (targetTables.value.some((t) => tableId(t)===tableId(table)) && !targetId.value) targetId.value=tableId(table)
  try {
    const data=await dbStructure(source.value.connectionId,table)
    if (srcTable.value!==table) return
    sourceColumns.value=data.columns
    sourceKey.value=data.columns.find((c)=>c.primaryKey)?.name ?? data.columns[0]?.name ?? ''
  } catch (e) { if (srcTable.value===table) leftError.value=asDbError(e).message }
})
watch(dstTable,async (table) => {
  targetColumns.value=[]; targetKey.value=''
  if (!table || !target.value) return
  try {
    const data=await dbStructure(target.value.connectionId,table)
    if (dstTable.value!==table) return
    targetColumns.value=data.columns
    targetKey.value=data.columns.find((c)=>c.name===sourceKey.value)?.name ?? data.columns.find((c)=>c.primaryKey)?.name ?? data.columns[0]?.name ?? ''
  } catch (e) { if (dstTable.value===table) rightError.value=asDbError(e).message }
})
watch(input,() => { result.value=null;plan.value=null;visible.value=100 })
watch(remove,() => { plan.value=null })
watch(filter,() => { visible.value=100 })

async function compare(): Promise<void> {
  if (!input.value || busy.value) return
  busy.value=true
  plan.value=null
  error.value=''
  visible.value=100
  try { result.value=await dbDataCompare(input.value) }
  catch (e) { error.value=errorMessage(asDbError(e)) }
  finally { busy.value=false }
}

async function preview(): Promise<void> {
  if (!input.value || busy.value) return
  busy.value=true
  error.value=''
  try { plan.value=await dbDataSyncPreview(input.value,remove.value) }
  catch (e) { error.value=errorMessage(asDbError(e)) }
  finally { busy.value=false }
}

async function run(): Promise<void> {
  const request=input.value
  const review=plan.value
  const removing=remove.value
  if (!request || !review || busy.value) return
  const id=request.pair.target.connectionId
  if (!(await confirm({ title:`Synchronize ${tableName(request.tables.target)}?`,
    body:removing?'Rows present only in the target will be deleted.':'Apply the reviewed row changes in a transaction.',
    action:'Run sync SQL',danger:removing || !!connById(id)?.production }))) return
  busy.value=true
  error.value=''
  try {
    const n=await withWriteLock(id,() => dbDataSyncApply(request,removing,review.fingerprint))
    if (n===null) return
    tabCommands.get(tableTabId(id,request.tables.target))?.refresh?.()
    toast(`Synchronized ${n} rows.`)
    busy.value=false
    await compare()
  } catch (e) { error.value=errorMessage(asDbError(e));plan.value=null }
  finally { busy.value=false }
}
</script>

<template>
  <section class="bd-work">
    <header class="dq-toolbar"><strong>Data compare</strong><span class="kd-sp"></span>
      <button class="kd-btn sm" type="button" @click="openDatabaseTool('transfer',source,target,srcTable)">Transfer data</button>
      <button class="kd-btn sm pri" type="button" :disabled="!input || busy" @click="compare">Compare</button>
    </header>
    <div class="bd-pickers">
      <div><DatabasePicker v-model="source" label="Source" :disabled="busy" />
        <div class="bd-fields">
          <select v-model="sourceId" class="kd-input" aria-label="Source table" :disabled="busy || leftLoading || !sourceTables.length">
            <option value="">{{ leftLoading ? 'Loading tables…' : 'Choose a table' }}</option>
            <option v-for="t in sourceTables" :key="tableId(t)" :value="tableId(t)">{{ tableName(t) }}</option>
          </select>
          <select v-model="sourceKey" class="kd-input" aria-label="Source key" :disabled="busy || !sourceColumns.length">
            <option value="">Choose key</option><option v-for="c in sourceColumns" :key="c.name">{{ c.name }}</option>
          </select>
        </div>
        <p v-if="leftError" class="dq-notice" role="alert">{{ leftError }}</p>
      </div>
      <div><DatabasePicker v-model="target" label="Target" :disabled="busy" />
        <div class="bd-fields">
          <select v-model="targetId" class="kd-input" aria-label="Target table" :disabled="busy || rightLoading || !targetTables.length">
            <option value="">{{ rightLoading ? 'Loading tables…' : 'Choose a table' }}</option>
            <option v-for="t in targetTables" :key="tableId(t)" :value="tableId(t)">{{ tableName(t) }}</option>
          </select>
          <select v-model="targetKey" class="kd-input" aria-label="Target key" :disabled="busy || !targetColumns.length">
            <option value="">Choose key</option><option v-for="c in targetColumns" :key="c.name">{{ c.name }}</option>
          </select>
        </div>
        <p v-if="rightError" class="dq-notice" role="alert">{{ rightError }}</p>
      </div>
    </div>
    <p v-if="target && connById(target.connectionId)?.production" class="dq-notice" role="status">Production target. Synchronization requires unlock.</p>
    <p v-if="error" class="dq-notice" role="alert">{{ error }}</p>
    <p v-if="busy" class="dq-summary" role="status">Working…</p>
    <p v-if="!result && !busy" class="dq-summary">Choose two tables and their unique key columns.</p>
    <template v-if="result">
      <div class="dq-toolbar" role="group" aria-label="Filter comparison results">
        <button class="kd-btn sm" type="button" :aria-pressed="filter==='all'" @click="filter='all'">All rows</button>
        <button v-for="stat in stats" :key="stat.id" class="kd-btn sm" type="button" :aria-pressed="filter===stat.id" @click="filter=stat.id">{{ stat.label }} · {{ stat.value }}</button>
      </div>
      <div class="bd-scroll">
        <table v-if="rows.length" class="bd-grid">
          <thead><tr><th>Key</th><th>State</th><th>Column</th><th>Source</th><th>Target</th></tr></thead>
          <tbody><template v-for="(row,i) in rows.slice(0,visible)" :key="i">
            <tr v-for="(cell,n) in row.cells.length ? row.cells : [null]" :key="n">
              <td>{{ cellText(row.key) }}</td><td>{{ differenceText[row.status] }}</td>
              <td>{{ cell?.column ?? '' }}</td><td>{{ cell ? cellText(cell.source) : '' }}</td><td>{{ cell ? cellText(cell.target) : '' }}</td>
            </tr>
          </template></tbody>
        </table>
        <p v-else class="dq-summary">No rows match this filter.</p>
        <button v-if="rows.length>visible" class="kd-btn sm" type="button" @click="visible+=100">Show more</button>
      </div>
      <div class="dq-toolbar">
        <label class="dq-check"><input v-model="remove" type="checkbox" :disabled="busy"> Delete rows only in target</label>
        <span v-if="result.skippedColumns.length" class="kd-help">Skipped columns: {{ result.skippedColumns.join(', ') }}</span>
        <span class="kd-sp"></span><button class="kd-btn sm" type="button" :disabled="busy" @click="preview">Preview sync SQL</button>
      </div>
    </template>
    <SyncSql v-if="plan && target" :plan="plan" :target="target" :busy="busy" @run="run" />
  </section>
</template>
