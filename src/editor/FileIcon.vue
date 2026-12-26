<script setup lang="ts">
// Chip jenis file (WS-K1), dipakai di Explorer, tab, Quick Open, Search, dan Problems.
import { computed } from 'vue'
import { fileIcon } from './fileIcons'

const props = defineProps<{ name: string }>()
const icon = computed(() => fileIcon(props.name))
</script>

<template>
  <span class="ke-fi" :style="{ background: icon.color }" aria-hidden="true">{{ icon.label }}</span>
</template>

<style scoped>
.ke-fi { width: 18px; height: 14px; flex: none; border-radius: 3px; font: 700 8.5px/14px var(--font-sans); text-align: center; color: var(--bg); letter-spacing: -.02em; overflow: hidden; }
</style>
