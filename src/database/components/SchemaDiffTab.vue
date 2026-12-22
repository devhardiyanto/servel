<script setup lang="ts">
// Schema diff (KD-S3): daftar objek berbeda, detail kolom dan index, lalu
// Sync SQL dari objek yang dicentang.
import { computed, ref, watch } from 'vue'
import { asDbError, dbSchemaDiff, dbSchemaSyncApply, dbSchemaSyncPreview, type DatabaseTarget, type SchemaDifference, type SqlReview } from '../api'
import { databasePair,errorMessage,tableName } from '../databaseTools'
import { connById, confirm, refreshConnection, toast, withWriteLock, type Tab } from '../store'
import { invalidateCompletion } from '../queryState'
import { changesFirst, columnAction, columnText, keyAction, objectNote, startsChecked } from '../schemaDiffView'
import { kindLabel } from '../connections'
import Icon from './Icon.vue'
import PairPicker from './PairPicker.vue'
import TargetNotice from './TargetNotice.vue'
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
    checked.value=diff.filter(startsChecked).map((row) => row.id)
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

const origin=computed(() => connById(source.value?.connectionId))
const isMysql=computed(() => destination.value?.kind==='mysql' || destination.value?.kind==='mariadb')
const version=(c:typeof origin.value) => c ? c.serverVersion ?? kindLabel(c.kind) : ''
const kinds=[{id:'table',label:'Tables'},{id:'view',label:'Views'},{id:'routine',label:'Functions'}]
const groups=computed(() => kinds.map((k) => ({...k,rows:changesFirst((rows.value ?? []).filter((r) => r.object.kind===k.id))})).filter((g) => g.rows.length))
const indexes=computed(() => active.value?.keys ?? [])
const keyTables=computed(() => [{label:'Indexes',rows:indexes.value.filter((k) => k.kind==='index')},{label:'Foreign keys',rows:indexes.value.filter((k) => k.kind==='foreignKey')}].filter((t) => t.rows.length))
const tone={added:'ok',removed:'err',changed:'warn',same:''} as const
const note=computed(() => `${checked.value.length} checked object${checked.value.length===1 ? '' : 's'}`)
</script>

<template>
  <section class="bd-work">
    <header class="bd-bar">
      <PairPicker v-model:source="source" v-model:target="target" :disabled="busy" />
      <span class="kd-sp"></span>
      <button class="kd-btn sm" :class="{pri:!rows}" type="button" :disabled="!input || busy" @click="compare"><span v-if="busy" class="kd-spin" aria-hidden="true"></span><Icon v-else name="refresh" />Compare</button>
    </header>
    <TargetNotice :target="target" :note="isMysql ? 'MySQL commits each DDL statement on its own: a failure halfway keeps earlier ones.' : ''" />
    <p v-if="error" class="bd-error" role="alert">{{ error }}</p>
    <p v-if="busy && !rows" class="bd-note" role="status">Comparing…</p>
    <p v-else-if="source && target && !input" class="bd-note">Source and target are the same database. Choose another one to compare.</p>
    <p v-else-if="!rows" class="bd-note">Choose two databases, then Compare. Kova reads tables, views and functions; nothing is changed.</p>
    <p v-else-if="!rows.length" class="bd-note">No tables, views, or functions found.</p>
    <div v-else class="bd-split">
      <aside aria-label="Object differences">
        <template v-for="g in groups" :key="g.id">
          <h3>{{ g.label }}</h3>
          <div v-for="row in g.rows" :key="row.id" class="bd-object" :class="[row.status,{on:selected===row.id}]">
            <input v-if="row.status!=='same'" v-model="checked" type="checkbox" :value="row.id" :disabled="busy || !!row.blocked" :title="row.blocked ?? undefined" :aria-label="`Synchronize ${tableName(row.object)}`">
            <span v-else></span>
            <button type="button" :aria-pressed="selected===row.id" :title="tableName(row.object)" @click="selected=row.id">
              <span>{{ tableName(row.object) }}</span>
              <span v-if="row.status!=='same'" class="kd-tag" :class="tone[row.status]">{{ row.status }}</span>
              <span class="kd-help">{{ objectNote(row) }}</span>
            </button>
          </div>
        </template>
        <p class="bd-note kd-help">Unchecked objects stay out of the SQL. Removals start unchecked.</p>
      </aside>
      <div v-if="active" class="bd-scroll">
        <div class="bd-bar"><strong class="kd-mono">{{ tableName(active.object) }}</strong>
          <span v-if="active.status!=='same'" class="kd-tag" :class="tone[active.status]">{{ active.status }}</span>
          <span class="kd-help">Source {{ version(origin) }} · Target {{ version(destination) }}.{{ origin?.kind!==destination?.kind ? ' Types are converted to the target engine.' : '' }}</span>
        </div>
        <p v-if="active.blocked" class="bd-error">{{ active.blocked }}</p>
        <table v-if="active.columns.length" class="bd-grid">
          <thead><tr><th class="rn">#</th><th>column</th><th>source</th><th>target</th><th>sync to target</th></tr></thead>
          <tbody><tr v-for="(c,i) in changesFirst(active.columns)" :key="c.name"><td class="rn">{{ i+1 }}</td><td>{{ c.name }}</td>
            <td :class="{none:!c.source}">{{ columnText(c.source) }}</td><td :class="{none:!c.target}">{{ columnText(c.target) }}</td>
            <td :class="{chg:c.status!=='same'}">{{ columnAction(c) }}</td></tr></tbody>
        </table>
        <template v-for="t in keyTables" :key="t.label">
          <h3 class="bd-sub">{{ t.label }}</h3>
          <table class="bd-grid">
            <thead><tr><th class="rn">#</th><th>name</th><th>source</th><th>target</th><th>sync to target</th></tr></thead>
            <tbody><tr v-for="(k,i) in t.rows" :key="k.name"><td class="rn">{{ i+1 }}</td><td>{{ k.name }}</td><td :class="{none:!k.source}">{{ k.source ?? 'missing' }}</td>
              <td :class="{none:!k.target}">{{ k.target ?? 'missing' }}</td><td class="chg">{{ keyAction(k) }}</td></tr></tbody>
          </table>
        </template>
        <p v-if="active.status==='same'" class="bd-note">Source and target are identical.</p>
        <p v-else-if="active.details.length && !active.columns.length" class="bd-note">{{ active.details.join(' ') }}</p>
      </div>
    </div>
    <SyncSql v-if="rows?.length" :plan="plan" :target="target" :note="note" :ready="!!checked.length" :busy="busy" @preview="preview" @run="run" />
  </section>
</template>
