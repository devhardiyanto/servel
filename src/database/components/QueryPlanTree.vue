<script setup lang="ts">
// Rencana query (KD-Q3): satu baris per langkah dengan baris nyata dan
// perkiraan, biaya, waktu, dan porsi waktu. Dipakai juga di tab project.
import { computed } from 'vue'
import type { PlanNode } from '../api'
import { planRows, planTitle } from '../planView'
import Icon from './Icon.vue'

const props = defineProps<{ nodes: PlanNode[]; canSuggest: (node: PlanNode) => boolean; canFocus?: (node: PlanNode) => boolean }>()
const emit = defineEmits<{ suggest: [node: PlanNode]; focus: [node: PlanNode] }>()
const rows = computed(() => planRows(props.nodes))
const number = (value: number | null, digits = 0) => (value === null ? '–' : value.toLocaleString('en-US', { maximumFractionDigits: digits }))
const ms = (value: number) => value.toLocaleString('en-US', { minimumFractionDigits: 1, maximumFractionDigits: value < 1 ? 2 : 1 })
const small = (value: number | null) => (value === null ? '–' : value.toLocaleString('en-US', { maximumFractionDigits: value < 10 ? 2 : 1 }))
</script>

<template>
  <div class="qp" role="table" aria-label="Plan steps">
    <div class="qp-head" role="row">
      <span role="columnheader" class="op"><span class="sr">step</span></span>
      <span class="m"><span role="columnheader">rows / est.</span><span role="columnheader">cost</span><span role="columnheader">time</span><span role="columnheader">share</span></span>
    </div>
    <div v-for="(row, i) in rows" :key="i" role="row" class="qp-row" :class="{ warn: row.warning, child: row.depth }" :style="{ marginLeft: `${Math.min(row.depth, 8) * 26}px` }">
      <component :is="canFocus?.(row.node) ? 'button' : 'div'" class="op" :type="canFocus?.(row.node) ? 'button' : undefined" :title="canFocus?.(row.node) ? 'Show this step in the query' : undefined"
        role="cell" @click="canFocus?.(row.node) && emit('focus', row.node)">
        <b>{{ planTitle(row.node) }}</b><span v-if="row.detail" :title="row.detail">{{ row.detail }}</span>
      </component>
      <button v-if="row.node.fullScan && canSuggest(row.node)" type="button" class="fix" @click="emit('suggest', row.node)">Suggest index</button>
      <span v-if="row.warning" class="flag"><Icon name="warn" :size="13" />{{ row.warning }}</span>
      <span class="m">
        <span role="cell"><b>{{ number(row.node.actualRows) }}</b> / {{ number(row.node.estimatedRows) }}</span>
        <span role="cell">{{ small(row.node.cost) }}</span>
        <span role="cell">{{ row.node.time === null ? '–' : ms(row.node.time) + ' ms' }}</span>
        <span role="cell"><span v-if="row.node.timeShare !== null" class="bar" role="img" :aria-label="`${number(row.node.timeShare)}% of time`"><span :style="{ width: `${row.node.timeShare}%` }"></span></span><template v-else>–</template></span>
      </span>
    </div>
  </div>
</template>

<style scoped>
.qp { display: flex; flex-direction: column; gap: 6px; padding: 10px 14px; container-type: inline-size; }
.qp-head { display: flex; padding: 0 13px; margin-bottom: -4px; font: 600 11.5px var(--font-sans); color: var(--muted); }
.qp-head .m { font: inherit; }
.sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
.qp-row { position: relative; display: flex; align-items: center; gap: 12px; min-height: 44px; padding: 5px 12px; border: 1px solid var(--border-strong); border-radius: var(--radius-sm); background: var(--surface); }
.qp-row.child::before { content: ''; position: absolute; left: -17px; top: -9px; width: 12px; height: 33px; border-left: 1px solid var(--border-strong); border-bottom: 1px solid var(--border-strong); border-bottom-left-radius: 4px; }
.qp-row.warn { border-color: color-mix(in srgb, var(--amber) 55%, transparent); background: color-mix(in srgb, var(--amber) 5%, var(--bg)); }
.op { display: flex; flex-direction: column; flex: 1; min-width: 0; text-align: left; padding: 0; border: 0; background: none; color: var(--text); font: inherit; }
.op b { font: 600 13px var(--font-sans); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.op span:not(.sr) { font: 11.5px var(--font-mono); color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
button.op { cursor: pointer; }
button.op:hover b { text-decoration: underline; text-underline-offset: 2px; }
button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; border-radius: 4px; }
.flag { display: inline-flex; align-items: center; gap: 6px; flex: none; height: 22px; padding: 0 8px; border: 1px solid color-mix(in srgb, var(--amber) 40%, transparent); border-radius: var(--radius-xs); color: var(--amber); background: color-mix(in srgb, var(--amber) 10%, transparent); font: 12px var(--font-sans); white-space: nowrap; }
.fix { flex: none; height: 24px; padding: 0 8px; border: 1px solid var(--border-strong); border-radius: var(--radius-xs); background: var(--surface2); color: var(--text); font: 500 12px var(--font-sans); white-space: nowrap; }
.m { display: grid; grid-template-columns: 100px 56px 60px 80px; gap: 10px; align-items: center; flex: none; text-align: right; font: 12px var(--font-mono); color: var(--muted); }
.m b { font-weight: 500; color: var(--text); }
.bar { display: block; height: 6px; border-radius: 3px; background: var(--surface3); overflow: hidden; }
.bar > span { display: block; height: 100%; background: var(--accent); }
.warn .bar > span { background: var(--amber); }
@container (max-width: 680px) {
  .qp-head { display: none; }
  .qp-row { flex-wrap: wrap; }
  .op { flex-basis: 100%; }
  .m { margin-left: auto; }
}
</style>
