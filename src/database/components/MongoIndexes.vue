<script setup lang="ts">
// Daftar index MongoDB (KD-R2): kunci, sifat, buat, dan hapus.
import { computed, ref } from 'vue'
import type { MongoIndexInput } from '../api'
import Icon from './Icon.vue'

const props = defineProps<{ indexes: string[] | null; loading: boolean; writing: boolean }>()
const emit = defineEmits<{ create: [form: MongoIndexInput]; drop: [name: string]; refresh: [] }>()
const adding = defineModel<boolean>('adding', { required: true })

const keys = ref('{"field": 1}')
const name = ref('')
const unique = ref(false)

interface Row { name: string; keys: string; notes: string }
const rows = computed<Row[]>(() => (props.indexes ?? []).map((source) => {
  const doc = JSON.parse(source) as Record<string, unknown>
  const options = { ...doc, ...(doc.options as Record<string, unknown> | undefined) }
  const notes = Object.entries(options).filter(([k]) => !['key', 'name', 'v', 'ns', 'options'].includes(k))
    .map(([k, v]) => (v === true ? k : `${k}: ${JSON.stringify(v)}`))
  return { name: typeof options.name === 'string' ? options.name : '', keys: JSON.stringify(doc.key ?? {}), notes: notes.join(', ') }
}))
</script>

<template>
  <div class="bd-bar">
    <span class="kd-help">{{ indexes ? 'The _id_ index is required by MongoDB and can\'t be dropped.' : '' }}</span><span class="kd-sp"></span>
    <button type="button" class="kd-btn sm quiet" :disabled="loading || writing" @click="emit('refresh')"><Icon name="refresh" />Refresh</button>
    <button type="button" class="kd-btn sm" :disabled="writing" @click="adding = !adding"><Icon v-if="!adding" name="plus" />{{ adding ? 'Cancel' : 'New index' }}</button>
  </div>
  <form v-if="adding" class="bd-bar" @submit.prevent="emit('create', { keys, name, unique })">
    <div class="bd-form">
      <div class="kd-f wide"><label for="mi-keys">Keys</label><input id="mi-keys" v-model="keys" class="kd-input mono" spellcheck="false" required /></div>
      <div class="kd-f"><label for="mi-name">Name</label><input id="mi-name" v-model="name" class="kd-input" placeholder="Set by MongoDB" /></div>
      <label class="kd-check mi-u"><input v-model="unique" type="checkbox" />Unique</label>
      <button type="submit" class="kd-btn pri" :disabled="writing">Create index</button>
    </div>
  </form>
  <div class="bd-scroll">
    <table v-if="rows.length" class="bd-grid">
      <thead><tr><th class="rn">#</th><th>name</th><th>keys</th><th>options</th><th></th></tr></thead>
      <tbody><tr v-for="(row, i) in rows" :key="i"><td class="rn">{{ i + 1 }}</td><td>{{ row.name }}</td><td>{{ row.keys }}</td><td>{{ row.notes }}</td>
        <td class="r"><button class="kd-btn sm quiet" type="button" :aria-label="`Drop index ${row.name}`" :disabled="writing || !row.name || row.name === '_id_'" @click="emit('drop', row.name)">Drop</button></td></tr></tbody>
    </table>
    <p v-else-if="indexes && !loading" class="bd-note">No indexes found.</p>
  </div>
</template>

<style scoped>
.mi-u { height: 30px; align-items: center; }
.mi-u input { margin: 0; }
</style>
