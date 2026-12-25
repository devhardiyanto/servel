<script setup lang="ts">
// Transfer data (KD-S4): lima langkah dari source ke target. Mapping memuat
// semua tabel sekaligus; kolom ditampilkan untuk tabel yang dipilih.
import { computed, ref, watch } from 'vue'
import { asDbError, dbDatabaseTables, dbQueryCancel, dbStructure, dbTransfer,
  type DatabaseTarget, type SchemaColumn, type TableRef, type TransferMode, type TransferProgress, type TransferSummary, type TransferTable } from '../api'
import { databasePair,errorMessage,tableId,tableName } from '../databaseTools'
import { confirm, connById, tabCommands, withWriteLock, type Tab } from '../store'
import DatabasePicker from './DatabasePicker.vue'
import Icon from './Icon.vue'
import TargetNotice from './TargetNotice.vue'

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
const count=(n:number,one:string) => `${n.toLocaleString('en-US')} ${one}${n===1 ? '' : 's'}`
const route=computed(() => `${connById(source.value?.connectionId)?.name ?? ''} (${source.value?.database}) to ${connById(target.value?.connectionId)?.name ?? ''} (${target.value?.database})`)
const skipped=(entry:Item) => entry.sourceCols.filter((c) => !entry.mapping[c.name]).map((c) => c.name)
const allTables=computed({ get:() => sourceTables.value.length>0 && selected.value.length===sourceTables.value.length, set:(on:boolean) => { selected.value=on ? sourceTables.value.map(tableId) : [] } })
/** Backend melaporkan nama tabel target. */
const progressOf=(entry:Item) => { const t=targetTables.value.find((t) => tableId(t)===entry.targetId); return t && latest.value.find((p) => p.table===tableName(t)) }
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
  entry.mapping=Object.fromEntries(entry.sourceCols.map((s) => [s.name,entry.targetCols.some((c)=>c.name===s.name && !c.generated) ? s.name : null]))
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
    <ol class="bd-steps" aria-label="Transfer steps">
      <li v-for="(label,i) in labels" :key="label" :class="{done:i+1<step}" :aria-current="step===i+1 ? 'step' : undefined">
        <span class="n"><Icon v-if="i+1<step" name="check" :size="12" /><template v-else>{{ i+1 }}</template></span>{{ label }}<span v-if="i+1<step" class="sr-only"> done</span>
      </li>
    </ol>
    <TargetNotice v-if="step>1" :target="target" />
    <p v-if="error" class="bd-error" role="alert">{{ error }}</p>
    <div class="bd-body">
      <template v-if="step===1">
        <p class="kd-help">Kova only reads from the source.</p>
        <div><DatabasePicker v-model="source" label="Copy from" :disabled="busy || loading" /></div>
      </template>
      <template v-else-if="step===2">
        <p class="kd-help">Tables must already exist in the target. Use Schema diff to create them first.</p>
        <div><DatabasePicker v-model="target" label="Copy to" :disabled="busy || loading" /></div>
        <p v-if="target && !pair" class="kd-res err" role="alert">Choose a different database than the source.</p>
      </template>
      <template v-else-if="step===3">
        <p v-if="!sourceTables.length" class="kd-help">The source database has no tables.</p>
        <template v-else>
          <label class="kd-check"><input v-model="allTables" type="checkbox" :disabled="loading"><b>All {{ count(sourceTables.length,'table') }}</b></label>
          <div class="tr-tables">
            <label v-for="t in sourceTables" :key="tableId(t)" class="kd-check"><input v-model="selected" type="checkbox" :value="tableId(t)" :disabled="loading"><span class="kd-mono">{{ tableName(t) }}</span></label>
          </div>
        </template>
      </template>
      <template v-else-if="step===4 && item">
        <p class="kd-help">{{ route }} · {{ count(mapping.length,'table') }}</p>
        <div class="bd-table"><table class="bd-grid">
          <thead><tr><th>Source table</th><th>Target table</th><th>Mode</th></tr></thead>
          <tbody><tr v-for="(entry,i) in mapping" :key="tableId(entry.table)" :class="{'tr-on':i===current}">
            <td><button type="button" class="tr-link" :aria-pressed="i===current" title="Show its columns" @click="current=i">{{ tableName(entry.table) }}</button>
              <span v-if="skipped(entry).length && entry.targetId" class="kd-help"> · {{ count(skipped(entry).length,'column') }} skipped</span></td>
            <td><select :value="entry.targetId" class="kd-input" :aria-label="`Target for ${tableName(entry.table)}`" :aria-invalid="!entry.targetId" :disabled="loading" @change="current=i; changeTarget(entry,$event)"><option value="">Choose a table</option>
              <option v-for="t in targetTables" :key="tableId(t)" :value="tableId(t)">{{ tableName(t) }}</option></select></td>
            <td><select v-model="entry.mode" class="kd-input" :aria-label="`Mode for ${tableName(entry.table)}`"><option value="append">Append</option><option value="skipExisting">Skip existing keys</option>
              <option v-if="!mysql" value="updateByKey">Update by key</option><option value="replace">Replace table</option></select></td>
          </tr></tbody>
        </table></div>
        <h3 class="tr-h">Columns of {{ tableName(item.table) }}</h3>
        <div class="bd-table"><table class="bd-grid">
          <thead><tr><th>Source column</th><th>Target column</th><th>State</th></tr></thead>
          <tbody><tr v-for="c in item.sourceCols" :key="c.name"><td>{{ c.name }} <span class="kd-faint">{{ c.dataType }}</span></td>
            <td><select v-model="item.mapping[c.name]" class="kd-input" :aria-label="`Map ${c.name}`" :disabled="!item.targetId">
              <option :value="null">Skip column</option><option v-for="dest in item.targetCols" :key="dest.name" :value="dest.name" :disabled="dest.generated">{{ dest.name }} · {{ dest.dataType }}</option>
            </select></td>
            <td><span class="kd-tag" :class="item.mapping[c.name] ? 'ok' : 'warn'">{{ !item.mapping[c.name] ? 'skipped' : item.targetCols.find((d) => d.name===item!.mapping[c.name])?.dataType.toLowerCase()===c.dataType.toLowerCase() ? 'same type' : 'converted' }}</span></td>
          </tr></tbody>
        </table></div>
      </template>
      <template v-else-if="step===5">
        <p class="kd-help">{{ route }}</p>
        <div class="bd-table"><table class="bd-grid">
          <thead><tr><th>Table</th><th>Skipped columns</th><th class="r">Rows copied</th><th>State</th></tr></thead>
          <tbody><tr v-for="entry in mapping" :key="tableId(entry.table)"><td>{{ tableName(entry.table) }}</td><td :class="{none:!skipped(entry).length}">{{ skipped(entry).join(', ') || 'none' }}</td>
            <td class="r">{{ progressOf(entry)?.processed.toLocaleString('en-US') ?? '' }}</td>
            <td><span class="kd-tag" :class="{ok:progressOf(entry)?.state==='done'}">{{ progressOf(entry)?.state ?? 'waiting' }}</span></td></tr></tbody>
        </table></div>
        <p role="status">
          <template v-if="busy">{{ stopped ? 'Stopping…' : 'Transferring…' }}</template>
          <template v-else-if="summary">{{ summary.stopped ? 'Stopped' : 'Finished' }}. {{ count(summary.tables,'table') }} completed, {{ count(summary.rows,'row') }} copied.</template>
        </p>
      </template>
    </div>
    <footer class="bd-bar foot">
      <span class="kd-help">Step {{ step }} of 5<template v-if="step>=4"> · Rows are written in batches of 500. Replace runs in one transaction, up to 10,000 rows.</template></span><span class="kd-sp"></span>
      <span v-if="loading" class="kd-spin" role="status" aria-label="Loading"></span>
      <button class="kd-btn sm quiet" type="button" :disabled="step===1 || busy || loading" @click="step--">Back</button>
      <button v-if="step<5" class="kd-btn sm pri" type="button" :disabled="!ready || loading" @click="next">Next: {{ labels[step] }}</button>
      <button v-else-if="busy" class="kd-btn sm danger" type="button" :disabled="stopped" @click="stop">Stop</button>
      <button v-else class="kd-btn sm pri" type="button" :disabled="!ready" @click="run"><Icon name="play" />Transfer {{ count(mapping.length,'table') }}</button>
    </footer>
  </section>
</template>

<style scoped>
.tr-tables { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 8px 16px; }
.tr-h { font: 600 12px var(--font-sans); color: var(--muted); }
.tr-on { background: color-mix(in srgb, var(--accent) 10%, transparent); }
.tr-link { border: 0; background: none; padding: 0; color: var(--text); font: inherit; text-align: left; }
.tr-link:hover { color: var(--accent); text-decoration: underline; }
.tr-link:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>
