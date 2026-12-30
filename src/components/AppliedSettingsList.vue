<script setup lang="ts">
// W10 "What was applied": setiap key dengan nilainya; key yang tidak dipakai
// disertai alasan singkat. Dipakai dialog import, panel workspace, dan
// Kova Editor. Kova tidak pernah menulis file setting.
import type { AppliedSettings } from '@/editor/api'

defineProps<{ applied: AppliedSettings }>()
</script>

<template>
  <div class="as">
    <p class="as-dim">
      {{ applied.used.length }} used · {{ applied.notUsed.length }} not used.
      <template v-if="applied.sources.length > 1">From {{ applied.sources.join(', ') }}.</template>
      Kova never writes to these files.
    </p>
    <template v-for="g in [{ name: 'Used', items: applied.used }, { name: 'Not used', items: applied.notUsed }]" :key="g.name">
      <template v-if="g.items.length">
        <h4 class="as-h">{{ g.name }} ({{ g.items.length }})</h4>
        <div class="as-box">
          <table class="as-t">
            <tbody>
              <tr v-for="i in g.items" :key="i.key"><th scope="row">{{ i.key }}</th><td>{{ i.value }}</td><td v-if="i.reason" class="as-why">{{ i.reason }}</td></tr>
            </tbody>
          </table>
        </div>
      </template>
    </template>
  </div>
</template>

<style scoped>
.as { display: flex; flex-direction: column; gap: 6px; font-size: 13px; }
.as-dim { margin: 0; color: var(--muted); font-size: 12px; }
.as-h { margin: 6px 0 0; font-size: 12px; font-weight: 600; color: var(--muted); }
.as-box { flex: none; border: 1px solid var(--border); border-radius: var(--radius-sm); overflow-x: auto; }
.as-t { width: 100%; border-collapse: collapse; font: 12px/1.4 var(--font-mono); }
.as-t th, .as-t td { width: 34%; padding: 6px 10px; text-align: left; vertical-align: top; overflow-wrap: anywhere; }
.as-t th { font-weight: 400; color: var(--text); }
.as-t td { color: var(--muted); }
.as-t tr + tr > * { border-top: 1px solid var(--border); }
.as-t .as-why { font-family: var(--font-sans); }
</style>
