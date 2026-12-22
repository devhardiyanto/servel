<script setup lang="ts">
// Source dan Target dalam satu baris dengan tombol tukar arah (KD-S3, S4).
import type { DatabaseTarget } from '../api'
import DatabasePicker from './DatabasePicker.vue'
import Icon from './Icon.vue'

defineProps<{ disabled?: boolean }>()
const source = defineModel<DatabaseTarget | null>('source', { required: true })
const target = defineModel<DatabaseTarget | null>('target', { required: true })

function swap(): void {
  const before = source.value
  source.value = target.value
  target.value = before
}
</script>

<template>
  <DatabasePicker v-model="source" label="Source" :disabled="disabled" />
  <slot name="source" />
  <button type="button" class="kd-ib" aria-label="Swap source and target" title="Swap source and target" :disabled="disabled || !source || !target" @click="swap"><Icon name="swap" /></button>
  <DatabasePicker v-model="target" label="Target" :disabled="disabled" />
  <slot name="target" />
</template>
