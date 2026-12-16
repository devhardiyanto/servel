<script setup lang="ts">
// Cari objek di semua koneksi tersambung (KD-O3). Panah bawah masuk ke
// hasil, Enter membuka: tabel dan view di tab data, kolom membuka tabelnya
// dengan kolom itu disorot.
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import Icon from './Icon.vue'
import { db, live } from '../store'
import { hitIcon, hitLabel, hitWhere, openHit, useObjectSearch } from '../useSearch'

const text = ref('')
const input = ref<HTMLInputElement | null>(null)
const sel = ref(0)
const list = ref<HTMLElement | null>(null)
const { results, busy, failed, searched } = useObjectSearch(text)

const connected = computed(() => db.connections.filter((c) => live(c.id).status === 'connected').length)
const inConns = computed(() => new Set(results.value.map((r) => r.connId)).size)

watch(results, () => { sel.value = 0 })
watch(sel, () => void nextTick(() => list.value?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' })))

function key(e: KeyboardEvent): void {
  const n = results.value.length
  if (e.key === 'ArrowDown') { e.preventDefault(); if (n) sel.value = (sel.value + 1) % n }
  else if (e.key === 'ArrowUp') { e.preventDefault(); if (n) sel.value = (sel.value - 1 + n) % n }
  else if (e.key === 'Enter') { e.preventDefault(); const r = results.value[sel.value]; if (r) openHit(r) }
}

onMounted(() => input.value?.focus())
defineExpose({ focus: () => input.value?.focus() })
</script>

<template>
  <div class="st">
    <label class="st-in">
      <Icon name="search" />
      <input
        ref="input" v-model="text" type="text" spellcheck="false" placeholder="Search tables, columns, views and functions" aria-label="Search objects"
        role="combobox" aria-expanded="true" aria-controls="st-list" :aria-activedescendant="results.length ? `st-o-${sel}` : undefined" @keydown="key"
      />
      <span v-if="busy" class="kd-spin" aria-hidden="true"></span>
    </label>

    <div class="kd-row" role="status">
      <span class="kd-tag" :class="connected ? 'ok' : ''">{{ connected ? 'All connected' : 'Nothing connected' }}</span>
      <span class="kd-help">
        <template v-if="!connected">Search looks in open connections. Open one in the sidebar first.</template>
        <template v-else-if="!text.trim()">Tables, columns, views, functions in {{ connected }} connection{{ connected === 1 ? '' : 's' }}.</template>
        <template v-else-if="busy">Searching…</template>
        <template v-else>{{ results.length }} match{{ results.length === 1 ? '' : 'es' }} in {{ inConns }} of {{ searched }} connection{{ searched === 1 ? '' : 's' }}.</template>
        <template v-if="failed.length"> {{ failed.length }} could not be searched.</template>
      </span>
    </div>

    <ul v-if="results.length" id="st-list" ref="list" class="kd-card st-list" role="listbox" aria-label="Search results">
      <li
        v-for="(r, i) in results" :id="`st-o-${i}`" :key="r.connId + r.hit.path.join('/') + i" role="option" :aria-selected="i === sel"
        class="kd-hl-row" :class="{ on: i === sel }" @mousedown.prevent="openHit(r)" @mousemove="sel = i"
      >
        <Icon :name="hitIcon(r)" /><b class="kd-mono">{{ hitLabel(r) }}</b>
        <span class="kd-faint w">{{ hitWhere(r) }}</span>
        <span class="kd-sp"></span>
        <span class="kd-tag">{{ r.hit.kind === 'routine' ? 'function' : r.hit.kind }}</span>
      </li>
    </ul>
    <p v-else-if="text.trim() && !busy && connected" class="kd-help">No tables, columns, views or functions match "{{ text.trim() }}".</p>
  </div>
</template>

<style scoped>
.st { padding: 14px 18px; display: flex; flex-direction: column; gap: 10px; min-height: 0; flex: 1; }
.st-in { display: flex; align-items: center; gap: 8px; height: 32px; padding: 0 10px; border-radius: var(--radius-xs); border: 1px solid var(--border-strong); background: var(--bg); color: var(--muted); max-width: 720px; }
.st-in:focus-within { outline: 2px solid var(--accent); outline-offset: -1px; }
.st-in input { flex: 1; min-width: 0; border: 0; background: none; color: var(--text); font: 13px var(--font-sans); outline: none; height: 30px; }
.st-list { list-style: none; margin: 0; padding: 0; max-width: 720px; overflow: auto; min-height: 0; }
.st-list li { cursor: pointer; }
.st-list li.on { background: var(--surface2); box-shadow: inset 2px 0 0 var(--accent); }
.st-list .w { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; font-size: 12px; }
</style>
