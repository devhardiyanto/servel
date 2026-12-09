<script setup lang="ts">
// W10 "What was applied": setiap key dengan nilainya; key yang tidak dipakai
// disertai alasan singkat. Dipakai pratinjau import (jendela utama) dan
// Kova Editor. Kova tidak pernah menulis file setting.
import type { AppliedSettings } from '@/editor/api'

defineProps<{ applied: AppliedSettings }>()
</script>

<template>
  <div class="as">
    <p class="as-dim">
      {{ applied.used.length }} used · {{ applied.notUsed.length }} not used.
      <template v-if="applied.sources.length">From {{ applied.sources.join(', ') }}.</template>
      Kova never writes to these files.
    </p>
    <template v-if="applied.used.length">
      <h4 class="as-h">Used ({{ applied.used.length }})</h4>
      <dl class="as-list">
        <template v-for="i in applied.used" :key="i.key">
          <dt>{{ i.key }}</dt>
          <dd>{{ i.value }}</dd>
        </template>
      </dl>
    </template>
    <template v-if="applied.notUsed.length">
      <h4 class="as-h">Not used ({{ applied.notUsed.length }})</h4>
      <dl class="as-list">
        <template v-for="i in applied.notUsed" :key="i.key">
          <dt>{{ i.key }}</dt>
          <dd>{{ i.value }} <span class="as-why">{{ i.reason }}</span></dd>
        </template>
      </dl>
    </template>
  </div>
</template>

<style scoped>
.as { display: flex; flex-direction: column; gap: 6px; font-size: 13px; }
.as-dim { margin: 0; color: var(--muted, #a2a6b2); font-size: 12px; }
.as-h { margin: 6px 0 0; font-size: 12px; font-weight: 600; }
.as-list { margin: 0; display: grid; grid-template-columns: minmax(140px, max-content) 1fr; gap: 2px 12px; max-height: 240px; overflow: auto; }
.as-list dt { font-family: var(--font-mono, monospace); font-size: 12px; word-break: break-all; }
.as-list dd { margin: 0; font-family: var(--font-mono, monospace); font-size: 12px; word-break: break-all; }
.as-why { font-family: inherit; color: var(--muted, #a2a6b2); }
</style>
