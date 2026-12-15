<script setup lang="ts">
// Tabel baca-saja untuk panel jendela utama: header redup, satu garis per baris.
// Nilai panjang dibungkus, tidak menggeser panel ke samping.
export interface UiTableColumn { key: string; label: string; mono?: boolean }

defineProps<{ columns: UiTableColumn[]; rows: Record<string, string>[]; caption: string; rowKey: string }>()
</script>

<template>
  <div class="ui-table-wrap">
    <table class="ui-table">
      <caption class="ui-table__cap">{{ caption }}</caption>
      <thead><tr><th v-for="c in columns" :key="c.key" scope="col">{{ c.label }}</th></tr></thead>
      <tbody>
        <tr v-for="r in rows" :key="r[rowKey]">
          <td v-for="c in columns" :key="c.key" :class="{ 'ui-table__mono': c.mono }">{{ r[c.key] }}</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.ui-table-wrap { min-width: 0; overflow-x: auto; }
.ui-table { width: 100%; border-collapse: collapse; font-size: var(--text-xs); }
.ui-table th, .ui-table td { padding: 6px 8px; text-align: left; vertical-align: top; border-bottom: 1px solid var(--border); }
.ui-table tbody tr:last-child td { border-bottom: 0; }
.ui-table th { color: var(--muted); font-weight: 500; white-space: nowrap; }
.ui-table td { color: var(--text); overflow-wrap: anywhere; }
.ui-table__mono { font-family: var(--font-mono); }
.ui-table__cap { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
</style>
