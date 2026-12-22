<script setup lang="ts">
// Satu tabel di ER diagram. Hanya atribut SVG, tanpa kelas CSS, supaya
// Export PNG menggambarnya persis sama.
import { computed } from 'vue'
import type { DiagramTable } from '../api'
import { columnHeight, columnLabel, headerHeight, tableHeight, tableWidth } from '../schemaDiagram'

const props = defineProps<{ table: DiagramTable; rows: string; x: number; y: number; selected: boolean; related: boolean; marked: (column: number) => boolean }>()
const name = computed(() => (props.table.table.schema ? `${props.table.table.schema}.` : '') + props.table.table.name)
const title = computed(() => {
  const max = 24 - props.rows.length
  return props.table.table.name.length > max ? props.table.table.name.slice(0, max - 1) + '…' : props.table.table.name
})
const isForeign = (column: string) => props.table.foreignKeys.some((f) => f.columns.includes(column))
</script>

<template>
  <g role="button" tabindex="0" :aria-label="`${name}, open Structure`" :aria-pressed="selected" :transform="`translate(${x} ${y})`">
    <title>{{ name }}</title>
    <rect :width="tableWidth" :height="tableHeight(table)" rx="8" fill="var(--surface)" :stroke-width="selected ? 2 : 1" :stroke="selected || related ? 'var(--accent)' : 'var(--border-strong)'" />
    <path :d="`M1 8 Q1 1 8 1 H${tableWidth - 8} Q${tableWidth - 1} 1 ${tableWidth - 1} 8 V${headerHeight} H1 Z`" fill="var(--surface2)" />
    <path d="M12.5 11.5h9v9h-9zM12.5 14.5h9M15.5 14.5v6" fill="none" stroke="var(--muted)" stroke-width="1.2" />
    <text x="30" y="21" fill="var(--text)" font-size="13" font-weight="600">{{ title }}</text>
    <text :x="tableWidth - 12" y="21" text-anchor="end" fill="var(--faint)" font-size="11" font-family="var(--font-mono)">{{ rows }}</text>
    <g v-for="(c, i) in table.columns" :key="c.name" :transform="`translate(0 ${headerHeight + columnHeight * i})`">
      <title>{{ c.name }} {{ c.dataType }}</title>
      <rect v-if="marked(i)" x="1" :width="tableWidth - 2" :height="columnHeight" fill="var(--accent)" fill-opacity="0.12" />
      <path v-if="c.primaryKey" d="M20.5 8a2.6 2.6 0 1 0 .1 0M22.6 10.6l3.6-3.6M24.6 9l1.6 1.6" fill="none" stroke="var(--amber)" stroke-width="1.2" transform="translate(-4 3)" />
      <g v-else-if="isForeign(c.name)">
        <rect x="10" y="5" width="20" height="14" rx="3" fill="var(--accent)" fill-opacity="0.12" stroke="var(--accent)" stroke-opacity="0.5" />
        <text x="20" y="15.5" text-anchor="middle" fill="var(--accent)" font-size="10" font-weight="600">FK</text>
      </g>
      <text x="36" y="16" fill="var(--text)" font-size="12" font-family="var(--font-mono)">{{ columnLabel(c.name, c.dataType).name }}</text>
      <text :x="tableWidth - 12" y="16" text-anchor="end" fill="var(--faint)" font-size="11" font-family="var(--font-mono)">{{ columnLabel(c.name, c.dataType).type }}</text>
    </g>
  </g>
</template>
