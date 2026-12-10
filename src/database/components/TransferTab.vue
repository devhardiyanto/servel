<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { asDbError, dbDatabaseTables, dbQueryCancel, dbStructure, dbTransfer,
  type DatabaseTarget, type SchemaColumn, type TableRef, type TransferMode, type TransferProgress, type TransferSummary, type TransferTable } from '../api'
import { databasePair,errorMessage,tableId,tableName } from '../databaseTools'
import { confirm, connById, tabCommands, withWriteLock, type Tab } from '../store'
import DatabasePicker from './DatabasePicker.vue'

const props=defineProps<{tab:Tab}>()
const source=ref<DatabaseTarget|null>(props.tab.toolSource ?? null)
const target=ref<DatabaseTarget|null>(props.tab.toolTarget ?? null)
const sourceTables=ref<TableRef[]>([])
const targetTables=ref<TableRef[]>([])
const selected=ref<string[]>([])
interface Item { table:TableRef; targetId:string; sourceCols:SchemaColumn[]; targetCols:SchemaColumn[]; mapping:Record<string,string|null>; mode:TransferMode }
const mapping=ref<Item[]>([])
const current=ref(0)
const step=ref(1)
const key=ref('')
const latest=ref<TransferProgress[]>([])
const summary=ref<TransferSummary|null>(null)
const busy=ref(false)
const loading=ref(false)
const stopped=ref(false)
const error=ref('')
const labels=['Source','Target','Tables','Mapping','Run']
const pair=computed(() => databasePair(source.value,target.value))
const item=computed(() => mapping.value[current.value])
const production=computed(() => !!target.value && connById(target.value.connectionId)?.production)
const mysql=computed(() => ['mysql','mariadb'].includes(connById(target.value?.connectionId)?.kind ?? ''))
const ready=computed(() => step.value===1 ? !!source.value : step.value===2 ? !!pair.value :
  step.value===3 ? selected.value.length>0 : mapping.value.length>0 && mapping.value.every((entry) =>
    !!entry.targetId && Object.values(entry.mapping).some(Boolean) &&
    new Set(Object.values(entry.mapping).filter(Boolean)).size===Object.values(entry.mapping).filter(Boolean).length))

watch(pair,() => { selected.value=[];mapping.value=[];summary.value=null })
tabCommands.set(props.tab.id,{ running:() => busy.value })

async function loadTables(): Promise<void> {
  if (!pair.value) return
  const [a,b]=await Promise.all([dbDatabaseTables(pair.value.source),dbDatabaseTables(pair.value.target)])
  sourceTables.value=a; targetTables.value=b
  if (props.tab.table && a.some((t) => tableId(t)===tableId(props.tab.table!))) selected.value=[tableId(props.tab.table)]
}

async function chooseTarget(entry:Item,targetId:string): Promise<void> {
  entry.targetId=targetId
  entry.targetCols=[]
  entry.mapping={}
  const t=targetTables.value.find((t)=>tableId(t)===targetId)
  if (!t || !target.value) return
  const schema=await dbStructure(target.value.connectionId,t)
  if (entry.targetId!==targetId) return
  entry.targetCols=schema.columns
  entry.mapping=Object.fromEntries(entry.sourceCols.map((s) => [s.name,entry.targetCols.some((c)=>c.name===s.name) ? s.name : null]))
}

async function next(): Promise<void> {
  if (!ready.value || busy.value || loading.value || step.value>=5) return
  loading.value=true
  error.value=''
  try {
    if (step.value===2) await loadTables()
    if (step.value===3 && source.value) {
      const entries:Item[]=[]
      for (const id of selected.value) {
        const table=sourceTables.value.find((t)=>tableId(t)===id)
        if (!table) continue
        const meta=await dbStructure(source.value.connectionId,table)
        const targetTable=targetTables.value.find((t)=>tableId(t)===id || t.name===table.name)
        const entry:Item={table,targetId:'',sourceCols:meta.columns,targetCols:[],mapping:{},mode:'append'}
        await chooseTarget(entry,targetTable ? tableId(targetTable) : '')
        entries.push(entry)
      }
      mapping.value=entries; current.value=0
    }
    step.value++
  } catch (e) { error.value=errorMessage(asDbError(e)) }
  finally { loading.value=false }
}

async function changeTarget(entry:Item,event:Event): Promise<void> {
  loading.value=true
  error.value=''
  try { await chooseTarget(entry,(event.target as HTMLSelectElement).value) }
  catch (e) { error.value=errorMessage(asDbError(e)) }
  finally { loading.value=false }
}

async function run(): Promise<void> {
  const input=pair.value
  if (!input || !ready.value || busy.value) return
  const transfers:TransferTable[]=mapping.value.map((entry) => ({
    tables:{source:entry.table,target:targetTables.value.find((t)=>tableId(t)===entry.targetId)!},
    columns:entry.sourceCols.map((c)=>({source:c.name,target:entry.mapping[c.name] ?? null})),
    mode:entry.mode,
  }))
  const replace=transfers.some((t)=>t.mode==='replace')
  if (!(await confirm({title:`Transfer data to ${input.target.database}?`,body:replace ?
    'Replace mode deletes the existing rows from the selected target tables before inserting the new rows.' :
    'Append and update modes commit batches as they finish. Stopping preserves completed batches.',
    action:'Transfer data',danger:replace || production.value}))) return
  busy.value=true;stopped.value=false;latest.value=[];summary.value=null;error.value=''
  key.value=crypto.randomUUID()
  try {
    const outcome=await withWriteLock(input.target.connectionId,() => {
      if (stopped.value) return Promise.resolve({rows:0,tables:0,stopped:true})
      return dbTransfer(key.value,input,transfers,(status)=>{
        const i=latest.value.findIndex((s)=>s.table===status.table)
        if (i<0) latest.value.push(status)
        else latest.value.splice(i,1,status)
      })
    })
    summary.value=outcome
  } catch (e) { error.value=errorMessage(asDbError(e)) }
  finally { busy.value=false;key.value='' }
}

async function stop(): Promise<void> {
  if (!busy.value || stopped.value) return
  stopped.value=true
  try { await dbQueryCancel(key.value) }
  catch (e) { error.value=errorMessage(asDbError(e)); stopped.value=false }
}
</script>

<template>
  <section class="bd-work">
    <header class="dq-toolbar"><strong>Transfer data</strong><span class="kd-sp"></span><span>Step {{ step }} of 5</span></header>
    <ol class="bd-steps" aria-label="Transfer steps">
      <li v-for="(label,i) in labels" :key="label" :aria-current="step===i+1 ? 'step' : undefined">{{ label }}</li>
    </ol>
    <div class="bd-wizard">
      <p v-if="error" class="dq-notice" role="alert">{{ error }}</p>
      <p v-if="loading" class="dq-summary" role="status">Loading…</p>
      <p v-if="production" class="dq-notice" role="status">Production target. Transfer requires unlock.</p>
      <DatabasePicker v-if="step===1" v-model="source" label="Source" :disabled="busy || loading" />
      <DatabasePicker v-else-if="step===2" v-model="target" label="Target" :disabled="busy || loading" />
      <div v-else-if="step===3" class="bd-stack">
        <strong>Choose tables to copy</strong>
        <p v-if="!sourceTables.length">The source database has no tables.</p>
        <label v-for="t in sourceTables" :key="tableId(t)" class="dq-check">
          <input v-model="selected" type="checkbox" :value="tableId(t)" :disabled="loading">{{ tableName(t) }}
        </label>
      </div>
      <div v-else-if="step===4 && item" class="bd-stack">
        <div class="bd-fields">
          <label>Source table<select v-model.number="current" class="kd-input"><option v-for="(entry,i) in mapping" :key="tableId(entry.table)" :value="i">{{ tableName(entry.table) }}</option></select></label>
          <label>Target table<select :value="item.targetId" class="kd-input" :disabled="loading" @change="changeTarget(item,$event)"><option value="">Choose a table</option>
            <option v-for="t in targetTables" :key="tableId(t)" :value="tableId(t)">{{ tableName(t) }}</option>
          </select></label>
          <label>Mode<select v-model="item.mode" class="kd-input"><option value="append">Append</option><option value="skipExisting">Skip existing keys</option>
            <option v-if="!mysql" value="updateByKey">Update by key</option><option value="replace">Replace table</option>
          </select></label>
        </div>
        <table class="bd-grid">
          <thead><tr><th>Source column</th><th>Destination column</th></tr></thead>
          <tbody><tr v-for="c in item.sourceCols" :key="c.name"><td>{{ c.name }} · {{ c.dataType }}</td>
            <td><select v-model="item.mapping[c.name]" class="kd-input" :aria-label="`Map ${c.name}`" :disabled="!item.targetId">
              <option :value="null">Skip column</option><option v-for="dest in item.targetCols" :key="dest.name" :value="dest.name">{{ dest.name }} · {{ dest.dataType }}</option>
            </select></td>
          </tr></tbody>
        </table>
      </div>
      <div v-else-if="step===5" class="bd-stack">
        <div v-for="entry in mapping" :key="tableId(entry.table)"><strong>{{ tableName(entry.table) }}</strong>
          <span v-if="entry.sourceCols.some((c)=>!entry.mapping[c.name])"> · Skipped columns:
            {{ entry.sourceCols.filter((c)=>!entry.mapping[c.name]).map((c)=>c.name).join(', ') }}</span>
        </div>
        <p v-if="!latest.length && !summary">Ready to transfer {{ mapping.length }} tables.</p>
        <div v-if="latest.length || summary || busy" role="status">
          <div v-for="entry in latest" :key="entry.table">{{ entry.table }} · {{ entry.processed }} processed · {{ entry.state }}</div>
          <span v-if="busy">{{ stopped ? 'Stopping…' : 'Transferring…' }}</span>
          <span v-else-if="summary">{{ summary.stopped ? 'Stopped' : 'Finished' }} · {{ summary.tables }} completed tables · {{ summary.rows }} processed rows</span>
        </div>
      </div>
    </div>
    <footer class="dq-toolbar">
      <button class="kd-btn sm quiet" type="button" :disabled="step===1 || busy || loading" @click="step--">Back</button><span class="kd-sp"></span>
      <button v-if="step<5" class="kd-btn sm pri" type="button" :disabled="!ready || loading" @click="next">Next: {{ labels[step] }}</button>
      <button v-else-if="busy" class="kd-btn sm danger" type="button" :disabled="stopped" @click="stop">Stop</button>
      <button v-else class="kd-btn sm pri" type="button" :disabled="!ready" @click="run">Transfer data</button>
    </footer>
  </section>
</template>
