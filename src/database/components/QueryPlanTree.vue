<script setup lang="ts">
import type { PlanNode } from '../api'

defineProps<{ nodes: PlanNode[]; canSuggest: (node: PlanNode) => boolean }>()
const emit = defineEmits<{ suggest: [node: PlanNode] }>()
const number = (value: number | null) => value === null ? 'Unavailable' : value.toLocaleString(undefined, { maximumFractionDigits: 3 })
</script>

<template>
  <ul class="dq-plan-tree">
    <li v-for="(node, index) in nodes" :key="index">
      <div class="dq-plan-node">
        <strong>{{ node.operation }}<template v-if="node.relation && !node.operation.toLowerCase().includes(node.relation.toLowerCase())"> · {{ node.relation }}</template></strong>
        <span v-if="node.fullScan" class="kd-tag warn">Full scan</span>
        <span v-if="node.largeSort" class="kd-tag warn">Sort</span>
        <span class="kd-sp"></span>
        <button v-if="node.fullScan && canSuggest(node)" type="button" class="kd-btn sm" @click="emit('suggest', node)">Suggest index</button>
        <dl>
          <div><dt>Actual rows</dt><dd>{{ number(node.actualRows) }}</dd></div>
          <div><dt>Estimated rows</dt><dd>{{ number(node.estimatedRows) }}</dd></div>
          <div><dt>Cost</dt><dd>{{ number(node.cost) }}</dd></div>
          <div><dt>Time</dt><dd>{{ node.time === null ? 'Unavailable' : number(node.time) + ' ms' }}</dd></div>
          <div><dt>Time share</dt><dd>{{ node.timeShare === null ? 'Unavailable' : number(node.timeShare) + '%' }}</dd></div>
        </dl>
      </div>
      <QueryPlanTree v-if="node.children.length" :nodes="node.children" :can-suggest="canSuggest" @suggest="emit('suggest', $event)" />
    </li>
  </ul>
</template>
