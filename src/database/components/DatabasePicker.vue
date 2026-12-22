<script setup lang="ts">
// Koneksi dan database dalam satu baris (KD-S3, S4).
import { computed, ref, watch } from 'vue'
import { asDbError, dbTree, type DatabaseTarget } from '../api'
import { colorCss, isBrowsable, isRemote } from '../connections'
import { connById, db } from '../store'

defineProps<{ label:string; disabled?:boolean }>()
const target=defineModel<DatabaseTarget|null>({ required:true })
const conn=ref(target.value?.connectionId ?? '')
const names=ref<string[]>([])
const loading=ref(false)
const error=ref('')
let sequence=0
const picked=computed(() => connById(conn.value))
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
  <span class="bd-target" role="group" :aria-label="label">
    <span class="kd-help">{{ label }}</span>
    <span class="bd-pick">
      <span v-if="picked" class="kd-sw" :style="{ background: colorCss(picked.color, picked.id) }" aria-hidden="true"></span>
      <select v-model="conn" :aria-label="`${label} connection`" :title="picked?.name" :disabled="disabled">
        <option value="">Choose a connection</option>
        <option v-for="c in connections" :key="c.id" :value="c.id">{{ c.name }}</option>
      </select>
    </span>
    <span v-if="picked?.production" class="kd-tag err">production</span>
    <span v-else-if="picked && isRemote(picked)" class="kd-tag warn">remote</span>
    <span v-if="conn" class="bd-pick">
      <select :aria-label="`${label} database`" :value="target?.database ?? ''" :disabled="disabled || loading || !names.length"
        @change="target={connectionId:conn,database:($event.target as HTMLSelectElement).value}">
        <option v-if="!names.length" value="">{{ loading ? 'Loading databases…' : 'No databases' }}</option>
        <option v-for="name in names" :key="name" :value="name">{{ name }}</option>
      </select>
    </span>
    <span v-if="error" class="kd-res err" role="alert">{{ error }} <button class="kd-btn sm" type="button" @click="load">Retry</button></span>
  </span>
</template>
