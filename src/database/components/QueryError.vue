<script setup lang="ts">
// Galat query (KD-X2): pesan server, baris yang salah, dan lompat ke sana.
import { computed } from 'vue'
import { errorLine } from '../errors'
import { copyText } from '../store'
import Icon from './Icon.vue'

const props = defineProps<{ line: number; error: string }>()
const emit = defineEmits<{ go: [line: number] }>()
const at = computed(() => errorLine(props.error, props.line))
</script>

<template>
  <div class="qe" role="alert">
    <Icon name="warn" :size="16" />
    <p><b>Line {{ at }}</b> {{ error }}</p>
    <button type="button" class="kd-btn sm quiet" @click="copyText(error, 'Error copied.')"><Icon name="copy" />Copy</button>
    <button type="button" class="kd-btn sm" @click="emit('go', at)">Go to line {{ at }}</button>
  </div>
</template>

<style scoped>
.qe { display: flex; align-items: flex-start; gap: 8px; margin: 10px 12px; padding: 10px 12px; border: 1px solid color-mix(in srgb, var(--red) 45%, transparent); border-radius: var(--radius-sm); background: color-mix(in srgb, var(--red) 8%, transparent); color: var(--red); overflow: auto; }
.qe .kd-icon { flex: none; margin-top: 2px; }
.qe p { flex: 1; min-width: 0; margin: 0; font: 12px/1.6 var(--font-mono); white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
.qe b { margin-right: 6px; }
</style>
