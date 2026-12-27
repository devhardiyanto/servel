<script setup lang="ts">
// Kolom yang ikut diekspor: yang tampil di grid, semua, atau pilihan sendiri (KD-D4).
import { nameList } from '../exportColumns'
import type { ExportColumns } from '../useExportColumns'

const props = defineProps<{ state: ExportColumns }>()
const { names, hidden, scope, custom, picked, pickedHidden, toggle, problems } = props.state
</script>

<template>
  <div class="kd-f">
    <span id="ex-cols" class="lb">Columns</span>
    <div class="kd-seg" role="radiogroup" aria-labelledby="ex-cols">
      <button v-if="hidden.length" type="button" role="radio" :aria-checked="scope === 'visible'" @click="scope = 'visible'">Visible ({{ names.length - hidden.length }})</button>
      <button type="button" role="radio" :aria-checked="scope === 'all'" @click="scope = 'all'">All ({{ names.length }})</button>
      <button type="button" role="radio" :aria-checked="scope === 'custom'" @click="scope = 'custom'">Custom</button>
    </div>
    <ul v-if="scope === 'custom'" class="ex-cl" aria-label="Columns to export">
      <li v-for="(n, i) in names" :key="i">
        <label><input type="checkbox" :checked="custom.has(i)" @change="toggle(i, ($event.target as HTMLInputElement).checked)" /><span class="n">{{ n }}</span><span v-if="hidden.includes(n)" class="kd-help">Hidden in grid</span></label>
      </li>
    </ul>
    <span v-if="!picked.length" class="kd-help ex-bad" role="alert">Select at least one column.</span>
    <span v-else class="kd-help" role="status">
      {{ picked.length }} of {{ names.length }} columns.
      <span v-if="pickedHidden.length" class="ex-warn">Includes {{ nameList(pickedHidden) }}, hidden in the grid.</span>
      <template v-else-if="hidden.length">Leaves out {{ nameList(hidden) }}, hidden in the grid.</template>
    </span>
    <span v-if="problems?.missing.length" class="kd-help ex-warn">Running this INSERT needs {{ nameList(problems.missing) }}: {{ problems.missing.length === 1 ? 'it has' : 'they have' }} no default and cannot be NULL.</span>
    <span v-if="problems?.generated.length" class="kd-help ex-warn">The server fills in {{ nameList(problems.generated) }}. Leave {{ problems.generated.length === 1 ? 'it' : 'them' }} out to run this INSERT.</span>
  </div>
</template>

<style scoped>
.ex-cl { list-style: none; margin: 0; padding: 6px 8px; max-height: 168px; overflow: auto; display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 2px 16px; border: 1px solid var(--border-strong); border-radius: var(--radius-xs); background: var(--bg); }
.ex-cl label { display: flex; align-items: center; gap: 8px; min-height: 24px; font-size: 12px; cursor: pointer; }
.ex-cl input { flex: none; width: 14px; height: 14px; margin: 0; accent-color: var(--accent); }
.ex-cl .n { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: var(--font-mono); }
.ex-cl .kd-help { flex: none; margin-left: auto; }
.kd-help.ex-bad { color: var(--red); }
.ex-warn, .kd-help.ex-warn { color: var(--amber); }
</style>
