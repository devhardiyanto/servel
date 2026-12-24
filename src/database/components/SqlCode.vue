<script setup lang="ts">
// SQL hanya baca dengan warna dari token tema.
import { computed } from 'vue'
import { sqlTokens } from '../sqlTokens'

const props = withDefaults(defineProps<{ sql: string; label: string; focusable?: boolean }>(), { focusable: true })
const tokens = computed(() => sqlTokens(props.sql))
</script>

<template>
  <pre :tabindex="focusable ? 0 : undefined" :aria-label="label"><span v-for="(t, i) in tokens" :key="i" :class="t.kind">{{ t.text }}</span></pre>
</template>

<style scoped>
.keyword { color: var(--accent); }
.string { color: var(--green); }
.number { color: var(--amber); }
.comment { color: var(--faint); font-style: italic; }
</style>
