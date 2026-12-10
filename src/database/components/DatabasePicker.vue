<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { asDbError, dbTree, type DatabaseTarget } from '../api'
import { isBrowsable } from '../connections'
import { connById, db } from '../store'

const props=defineProps<{ label:string; disabled?:boolean }>()
const target=defineModel<DatabaseTarget|null>({ required:true })
const conn=ref(target.value?.connectionId ?? '')
const names=ref<string[]>([])
const loading=ref(false)
const error=ref('')
let sequence=0
const connections=computed(() => db.connections.filter((c) => isBrowsable(c.kind)))

async function load(): Promise<void> {
  const token=++sequence
  const id=conn.value
  const previous=target.value?.connectionId===id ? target.value.database : ''
  names.value=[]
  error.value=''
  loading.value=!!id
  if (!id) { target.value=null; return }
  if (!previous) target.value=null
  try {
    const values=(await dbTree(id,[])).map((node) => node.name)
    if (token!==sequence) return
    names.value=values
    const preferred=connById(id)?.database ?? ''
    const database=values.includes(previous) ? previous : values.includes(preferred) ? preferred : values[0]
    target.value=database ? { connectionId:id,database } : null
  } catch (e) {
    if (token===sequence) { target.value=null; error.value=asDbError(e).message }
  } finally { if (token===sequence) loading.value=false }
}

watch(conn,load,{ immediate:true })
watch(target,(value) => { if (value && value.connectionId!==conn.value) conn.value=value.connectionId })
</script>

<template>
  <fieldset class="bd-picker" :disabled="props.disabled">
    <legend>{{ label }}</legend>
    <select v-model="conn" class="kd-input" :aria-label="`${label} connection`">
      <option value="">Choose a connection</option>
      <option v-for="c in connections" :key="c.id" :value="c.id">{{ c.name }}</option>
    </select>
    <select class="kd-input" :aria-label="`${label} database`" :value="target?.database ?? ''" :disabled="loading || !names.length"
      @change="target={connectionId:conn,database:($event.target as HTMLSelectElement).value}">
      <option v-if="!names.length" value="">{{ loading ? 'Loading databases…' : 'Choose a database' }}</option>
      <option v-for="name in names" :key="name" :value="name">{{ name }}</option>
    </select>
    <span v-if="loading" class="kd-help" role="status">Loading databases…</span>
    <div v-else-if="error" class="dq-notice" role="alert">{{ error }} <button class="kd-btn sm" type="button" @click="load">Retry</button></div>
    <span v-else-if="conn && !names.length" class="kd-help">No accessible databases.</span>
  </fieldset>
</template>
