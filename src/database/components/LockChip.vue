<script setup lang="ts">
// Chip kunci production (KD-X1): hitung mundur saat terbuka dengan Lock now,
// atau "Writes locked" dengan tombol Unlock.
import { computed } from 'vue'
import Icon from './Icon.vue'
import { db, lockNow, lockOf, requestUnlock } from '../store'
import { formatCountdown, remainingMs } from '../timing'

const props = defineProps<{ connId: string; compact?: boolean }>()
const left = computed(() => remainingMs(lockOf(props.connId), db.now))
</script>

<template>
  <span v-if="left > 0" class="lc on" role="status">
    <span>Writes unlocked <span class="t">{{ formatCountdown(left) }}</span></span>
    <button type="button" @click="lockNow(connId)">Lock now</button>
  </span>
  <span v-else class="lc off">
    <Icon name="lock" :size="12" /><span>Writes locked</span>
    <button v-if="!compact" type="button" @click="requestUnlock(connId)">Unlock</button>
  </span>
</template>

<style scoped>
.lc { display: inline-flex; align-items: center; gap: 6px; height: 20px; padding: 0 3px 0 8px; border-radius: var(--radius-xs); font: 600 12px var(--font-sans); white-space: nowrap; flex: none; }
.lc.on { background: var(--red); color: var(--bg); }
.lc.on .t { font-variant-numeric: tabular-nums; }
.lc.off { color: var(--red); background: color-mix(in srgb, var(--red) 12%, transparent); }
.lc.off:not(:has(button)) { padding-right: 8px; }
.lc button { height: 16px; padding: 0 6px; border: 0; border-radius: 4px; font: 600 11px var(--font-sans); }
.lc.on button { background: rgba(0, 0, 0, .2); color: var(--bg); }
.lc.off button { background: color-mix(in srgb, var(--red) 18%, transparent); color: var(--red); }
.lc button:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
</style>
