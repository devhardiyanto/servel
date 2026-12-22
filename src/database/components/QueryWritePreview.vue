<script setup lang="ts">
// Pratinjau UPDATE dan DELETE (KD-Q4): SELECT setara, baris yang terkena,
// lalu konfirmasi dengan jumlah barisnya.
import { ref, watch } from 'vue'
import type { QueryPreview } from '../api'
import { emptyBuffer } from '../editBuffer'
import DataGrid, { type CellPos } from './DataGrid.vue'

const props = defineProps<{ preview: QueryPreview; rowLabel: (count: number) => string }>()
const emit = defineEmits<{ close: [confirmed: boolean] }>()
const active = ref<CellPos | null>(null)
const selected = ref<number[]>([])
const buffer = emptyBuffer()
watch(() => props.preview, () => { active.value = null; selected.value = [] })
</script>

<template>
  <div class="dq-result-body dq-preview" role="tabpanel" aria-label="Write preview">
    <div class="dq-summary">{{ preview.reason || 'Read-only preview. Review the affected rows before running the write.' }}</div>
    <pre v-if="preview.sql">{{ preview.sql }}</pre>
    <DataGrid v-if="preview.data" v-model:active="active" v-model:selected="selected"
      :columns="preview.data.columns" :rows="preview.data.rows" :buffer="buffer" :sorts="[]" :hidden="[]" :offset="0"
      :preview="{ deleted: preview.deleted, updated: preview.updated }" read-only />
    <div class="dq-summary">
      <div v-if="preview.data">
        <strong>{{ rowLabel(preview.data.count) }} matched in {{ preview.table }}</strong>
        <div>Runs in a transaction. A different row count rolls back the write.</div>
        <div v-if="preview.data.count > preview.data.rows.length">Showing the first {{ preview.data.rows.length }} rows.</div>
      </div>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn quiet sm" @click="emit('close', false)">Cancel</button>
      <button type="button" class="kd-btn pri sm" @click="emit('close', true)">{{ preview.data ? `Run ${preview.deleted ? 'DELETE' : 'UPDATE'} on ${rowLabel(preview.data.count)}` : 'Run without preview' }}</button>
    </div>
  </div>
</template>
