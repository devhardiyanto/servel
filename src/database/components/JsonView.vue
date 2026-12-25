<script setup lang="ts">
// JSON berwarna dari token tema; teks yang bukan JSON tampil apa adanya.
import { computed } from 'vue'
import { jsonTokens, shellValues } from '../jsonTokens'
import { prettyJson } from '../cells'

const props = defineProps<{ text: string; empty?: string; shell?: boolean }>()
const pretty = computed(() => prettyJson(props.text))
const tokens = computed(() => (pretty.value ? jsonTokens(props.shell ? shellValues(pretty.value) : pretty.value) : null))
</script>

<template>
  <pre v-if="tokens" class="jv"><span v-for="(t, i) in tokens" :key="i" :class="`jv-${t.kind}`">{{ t.text }}</span></pre>
  <pre v-else>{{ text || empty }}</pre>
</template>

<style scoped>
.jv-key { color: var(--accent); }
.jv-string { color: var(--green); }
.jv-number, .jv-literal { color: var(--amber); }
.jv-null { color: var(--faint); font-style: italic; }
.jv-punct { color: var(--muted); }
</style>
