<script setup lang="ts">
// Data compare (KD-S4): satu tabel di dua koneksi lewat kolom kunci. Kartu
// angka menyaring baris; Sync SQL membuat target sama dengan source.
import { computed, ref, watch } from 'vue'
import { asDbError, dbDataCompare, dbDataSyncApply, dbDataSyncPreview, dbDatabaseTables, dbStructure,
  type DataCompareInput, type DataComparison, type DatabaseTarget, type Difference, type SchemaColumn, type SqlReview, type TableRef } from '../api'
import { cellText } from '../cells'
import { databasePair, errorMessage, tableId, tableName } from '../databaseTools'
import { databaseTools } from '../databaseState'
import { connById, confirm, db, openDatabaseTool, tabCommands, tableTabId, toast, withWriteLock, type Tab } from '../store'
import Icon from './Icon.vue'
import PairPicker from './PairPicker.vue'
import TargetNotice from './TargetNotice.vue'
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
  {id:'added' as const,label:'only in source',value:result.value.sourceOnly},
  {id:'removed' as const,label:'only in target',value:result.value.targetOnly},
  {id:'changed' as const,label:'different',value:result.value.different},
  {id:'same' as const,label:'same',value:result.value.same},
] : [])

let l=0
let r=0
/** Tabel terakhir yang dipilih, supaya tetap terpilih setelah arah ditukar. */
let preferred=props.tab.table
const tag={added:{text:'only in source',tone:'ok'},removed:{text:'only in target',tone:'err'},changed:{text:'different',tone:'warn'},same:{text:'same',tone:''}} as const
/** Kunci target dipilih sendiri hanya bila namanya berbeda dari sumber. */
const ownTargetKey=computed(() => targetColumns.value.length>0 && !targetColumns.value.some((c) => c.name===sourceKey.value))
watch(source,async (value) => {
  const seq=++l
  sourceTables.value=[]; sourceId.value=''; sourceColumns.value=[]; sourceKey.value=''; leftError.value=''
  leftLoading.value=!!value
  try {
    if (!value) return
    const list=await dbDatabaseTables(value)
    if (seq!==l) return
    sourceTables.value=list
    const wanted=preferred && tableId(preferred)
    if (wanted && list.some((t) => tableId(t)===wanted)) sourceId.value=wanted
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
  preferred=table
  const own=db.tabs.find((t) => t.id===props.tab.id)
  if (own) own.title=`${databaseTools.dataCompare} · ${table.name}`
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
watch(sourceKey,(name) => { if (targetColumns.value.some((c) => c.name===name)) targetKey.value=name })
watch(input,() => { result.value=null;plan.value=null;visible.value=100 })
watch(remove,() => { plan.value=null })
watch(filter,() => { visible.value=100 })
const pick=(id:Difference) => { filter.value=filter.value===id ? 'all' : id }
const firstRows=computed(() => {
  let n=0
  return rows.value.slice(0,visible.value).flatMap((row) => (row.cells.length ? row.cells : [null]).map((cell,i) => ({ row,cell,first:i===0,n:++n })))
})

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
    toast(`Synchronized ${n.toLocaleString('en-US')} rows.`)
    busy.value=false
    await compare()
  } catch (e) { error.value=errorMessage(asDbError(e));plan.value=null }
  finally { busy.value=false }
}
</script>

<template>
  <section class="bd-work">
    <header class="bd-bar">
      <PairPicker v-model:source="source" v-model:target="target" :disabled="busy">
        <template #source><span class="bd-pick">
          <select v-model="sourceId" aria-label="Source table" :disabled="busy || leftLoading || !sourceTables.length">
            <option value="">{{ leftLoading ? 'Loading tables…' : 'Choose a table' }}</option>
            <option v-for="t in sourceTables" :key="tableId(t)" :value="tableId(t)">{{ tableName(t) }}</option>
          </select></span></template>
        <template #target><span class="bd-pick">
          <select v-model="targetId" aria-label="Target table" :disabled="busy || rightLoading || !targetTables.length">
            <option value="">{{ rightLoading ? 'Loading tables…' : 'Choose a table' }}</option>
            <option v-for="t in targetTables" :key="tableId(t)" :value="tableId(t)">{{ tableName(t) }}</option>
          </select></span></template>
      </PairPicker>
      <label v-if="sourceColumns.length" class="bd-target"><span class="kd-help">Key</span><span class="bd-pick">
        <select v-model="sourceKey" aria-label="Key column" :disabled="busy"><option value="">Choose key</option><option v-for="c in sourceColumns" :key="c.name">{{ c.name }}</option></select>
      </span></label>
      <label v-if="ownTargetKey" class="bd-target"><span class="kd-help">Target key</span><span class="bd-pick">
        <select v-model="targetKey" aria-label="Target key column" :disabled="busy"><option value="">Choose key</option><option v-for="c in targetColumns" :key="c.name">{{ c.name }}</option></select>
      </span></label>
      <span class="bd-acts">
      <button class="kd-btn sm" :class="{pri:!result}" type="button" :disabled="!input || busy" @click="compare"><span v-if="busy" class="kd-spin" aria-hidden="true"></span><Icon v-else name="refresh" />Compare</button>
      <button class="kd-btn sm" type="button" @click="openDatabaseTool('transfer',source,target,srcTable)"><Icon name="swap" />Transfer data</button></span>
    </header>
    <TargetNotice :target="target" />
    <p v-if="leftError" class="bd-error" role="alert">Source: {{ leftError }}</p>
    <p v-if="rightError" class="bd-error" role="alert">Target: {{ rightError }}</p>
    <p v-if="error" class="bd-error" role="alert">{{ error }}</p>
    <p v-if="busy && !result" class="bd-note" role="status">Comparing rows…</p>
    <p v-else-if="!result" class="bd-note">{{ source && target && !pair ? 'Source and target are the same database. Choose another one to compare.' : 'Choose a table on both sides and the column that identifies each row, then Compare.' }}</p>
    <template v-if="result">
      <div class="bd-stats" role="group" aria-label="Filter rows">
        <button v-for="stat in stats" :key="stat.id" type="button" :aria-pressed="filter===stat.id" :title="filter===stat.id ? 'Show all rows' : `Show only rows that are ${stat.label}`" @click="pick(stat.id)">
          <b>{{ stat.value.toLocaleString('en-US') }}</b><span>{{ stat.label }}</span></button>
      </div>
      <div class="bd-scroll bd-fill">
        <table v-if="rows.length" class="bd-grid">
          <thead><tr><th class="rn">#</th><th>{{ sourceKey }}</th><th>state</th><th>column</th><th>source</th><th>target</th></tr></thead>
          <tbody><tr v-for="line in firstRows" :key="line.n">
            <td class="rn">{{ line.n }}</td><td>{{ line.first ? cellText(line.row.key) : '' }}</td>
            <td><span v-if="line.first" class="kd-tag" :class="tag[line.row.status].tone">{{ tag[line.row.status].text }}</span></td>
            <td>{{ line.cell?.column ?? '' }}</td><td :class="{none:line.cell?.source===null}">{{ line.cell ? cellText(line.cell.source) : '' }}</td>
            <td :class="{none:line.cell?.target===null,chg:line.row.status==='changed'}">{{ line.cell ? cellText(line.cell.target) : '' }}</td>
          </tr></tbody>
        </table>
        <p v-else class="bd-note">{{ filter==='all' ? 'Both tables are empty.' : 'No rows in this group.' }}</p>
        <button v-if="rows.length>visible" class="kd-btn sm bd-more" type="button" @click="visible+=100">Show more</button>
      </div>
      <SyncSql :plan="plan" :target="target" note="target becomes like source" :ready="!!(result.sourceOnly || result.different || (remove && result.targetOnly))" :busy="busy" @preview="preview" @run="run">
        <span class="kd-check bd-del"><button id="dc-del" type="button" role="switch" class="kd-tog danger" :aria-checked="remove" :disabled="busy" @click="remove=!remove"></button><label for="dc-del">Delete rows only in target</label></span>
        <span v-if="result.skippedColumns.length" class="kd-help">Skipped columns: {{ result.skippedColumns.join(', ') }}</span>
      </SyncSql>
    </template>
  </section>
</template>

<style scoped>
.bd-fill { flex: 1; min-height: 130px; border-top: 1px solid var(--border); }
.bd-more { margin: 10px 12px; }
.bd-del { align-items: center; font-size: 12px; gap: 8px; }
</style>
