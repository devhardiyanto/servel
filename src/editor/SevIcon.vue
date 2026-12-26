<script setup lang="ts">
// Ikon tingkat masalah; bentuknya berbeda supaya warna bukan satu-satunya penanda.
withDefaults(defineProps<{ kind: 'error' | 'warning' | 'info' | 'hint' | 'ok'; size?: number }>(), { size: 14 })
</script>

<template>
  <svg class="ke-sev" :class="kind" :width="size" :height="size" viewBox="0 0 16 16" aria-hidden="true">
    <template v-if="kind === 'error'"><circle cx="8" cy="8" r="6" /><path d="M6 6l4 4M10 6l-4 4" /></template>
    <path v-else-if="kind === 'warning'" d="M8 2.5L14 13H2zM8 7v2.5M8 11.2h.01" />
    <path v-else-if="kind === 'ok'" d="M3.5 8.5l3 3 6-7" />
    <template v-else><circle cx="8" cy="8" r="6" /><path d="M8 7.5v3.5M8 5.2h.01" /></template>
  </svg>
</template>

<style scoped>
.ke-sev { flex: none; fill: none; stroke: currentColor; stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round; color: var(--accent); }
.ke-sev.error { color: var(--red); }
.ke-sev.warning { color: var(--amber); }
.ke-sev.ok { color: var(--green); }
</style>
