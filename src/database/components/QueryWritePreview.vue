<script setup lang="ts">
// Pratinjau UPDATE dan DELETE (KD-Q4): SELECT setara, baris yang terkena,
// lalu konfirmasi dengan jumlah barisnya.
import { ref, watch } from 'vue'
import type { QueryPreview } from '../api'
import { emptyBuffer } from '../editBuffer'
import Icon from './Icon.vue'
import SqlCode from './SqlCode.vue'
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
    <p class="note"><Icon name="eye" /><span v-if="preview.reason">{{ preview.reason }}</span>
      <span v-else><b>Read-only preview.</b> Kova ran the SELECT below instead of your {{ preview.deleted ? 'DELETE' : 'UPDATE' }}. Nothing was written.</span></p>
    <SqlCode v-if="preview.sql" :sql="preview.sql" label="Preview query" />
    <DataGrid v-if="preview.data" v-model:active="active" v-model:selected="selected"
      :columns="preview.data.columns" :rows="preview.data.rows" :buffer="buffer" :sorts="[]" :hidden="[]" :offset="0"
      :preview="{ deleted: preview.deleted, updated: preview.updated }" read-only />
    <div class="run">
      <div v-if="preview.data">
        <strong>{{ rowLabel(preview.data.count) }} will {{ preview.deleted ? 'be deleted from' : 'change in' }} {{ preview.table }}</strong>
        <span class="kd-help">Runs in a transaction. A different count at run time rolls back and shows both counts.{{ preview.data.count > preview.data.rows.length ? ` Showing the first ${preview.data.rows.length} rows.` : '' }}</span>
      </div>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn quiet" @click="emit('close', false)">Cancel</button>
      <button type="button" class="kd-btn" :class="preview.deleted ? 'danger solid' : 'pri'" @click="emit('close', true)"><Icon name="play" />{{ preview.data ? `Run ${preview.deleted ? 'DELETE' : 'UPDATE'} on ${rowLabel(preview.data.count)}` : 'Run without preview' }}</button>
    </div>
  </div>
</template>

<style scoped>
.note { display: flex; align-items: center; gap: 8px; margin: 0; padding: 7px 12px; font-size: 12.5px; background: color-mix(in srgb, var(--accent) 7%, transparent); border-bottom: 1px solid var(--border); }
.note .kd-icon { flex: none; color: var(--muted); }
.run { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; padding: 9px 12px; border-top: 1px solid color-mix(in srgb, var(--amber) 55%, transparent); background: color-mix(in srgb, var(--amber) 9%, transparent); flex: none; }
.run > div { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
</style>
