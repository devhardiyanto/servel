<script setup lang="ts">
// Label method HTTP: lebar tetap supaya URI sejajar, warna sama di Inspector dan Routes.
defineProps<{ method: string }>()
</script>

<template>
  <span class="ui-meth" :class="`ui-meth--${method.toLowerCase()}`">{{ method }}</span>
</template>

<style scoped>
.ui-meth { flex: none; display: inline-block; min-width: 52px; padding: 1px 5px; border: 1px solid var(--border-strong); border-radius: 4px; font: 500 var(--text-xs) var(--font-mono); text-align: center; color: var(--muted); }
.ui-meth--get, .ui-meth--head { color: var(--green); border-color: color-mix(in srgb, var(--green) 35%, transparent); }
.ui-meth--post { color: var(--accent); border-color: color-mix(in srgb, var(--accent) 35%, transparent); }
.ui-meth--put, .ui-meth--patch { color: var(--amber); border-color: color-mix(in srgb, var(--amber) 35%, transparent); }
.ui-meth--delete { color: var(--red); border-color: color-mix(in srgb, var(--red) 35%, transparent); }
</style>
