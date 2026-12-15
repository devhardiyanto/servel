<script setup lang="ts">
// Columns: cari nama kolom, centang untuk tampil, atau Show/Hide semua yang
// cocok sekaligus. Pilihan disimpan per tabel di perangkat ini. Hanya grid
// yang berubah; SELECT tetap mengambil semua kolom supaya edit tetap aman.
import { computed, nextTick, ref, watch } from 'vue'
import { applyToMatches, columnMatches } from '../columnFilter'

const props = defineProps<{ columns: { name: string; type: string }[]; storageKey: string }>()
const hidden = defineModel<string[]>({ required: true })

const open = ref(false)
const query = ref('')
const input = ref<HTMLInputElement | null>(null)
const names = computed(() => props.columns.map((c) => c.name))
const matching = computed(() => props.columns.filter((c) => columnMatches(c.name, query.value)))
const shown = computed(() => names.value.length - hidden.value.filter((n) => names.value.includes(n)).length)

function read(): string[] {
  try {
    const raw = localStorage.getItem(props.storageKey)
    const list = raw ? (JSON.parse(raw) as unknown) : []
    return Array.isArray(list) ? list.filter((n): n is string => typeof n === 'string') : []
  } catch {
    return []
  }
}

// Kolom yang sudah tidak ada di tabel diabaikan; minimal satu tetap tampil.
watch(names, (all) => {
  if (!all.length) return
  const saved = read().filter((n) => all.includes(n))
  hidden.value = saved.length >= all.length ? saved.slice(1) : saved
}, { immediate: true })

watch(hidden, (list) => {
  try {
    if (list.length) localStorage.setItem(props.storageKey, JSON.stringify(list))
    else localStorage.removeItem(props.storageKey)
  } catch {
    // Hanya kenyamanan; tanpa penyimpanan pilihan berlaku sampai tab ditutup.
  }
})

function toggle(name: string): void {
  if (hidden.value.includes(name)) hidden.value = hidden.value.filter((n) => n !== name)
  else if (shown.value > 1) hidden.value = [...hidden.value, name]
}

async function show(): Promise<void> {
  open.value = !open.value
  if (open.value) {
    await nextTick()
    input.value?.focus()
  }
}
</script>

<template>
  <div class="cf" @keydown.esc.stop="open = false">
    <button type="button" class="kd-btn sm quiet" :aria-expanded="open" aria-haspopup="dialog" :title="`${shown} of ${names.length} columns shown`" @click="show">
      Columns {{ shown < names.length ? `${shown}/${names.length}` : '' }}
    </button>
    <div v-if="open" class="cf-pop" role="dialog" aria-label="Choose columns">
      <input ref="input" v-model="query" class="kd-input mono" type="search" placeholder="Filter columns, e.g. _at, name" aria-label="Filter columns" />
      <div class="cf-acts">
        <button type="button" class="kd-btn sm" :disabled="!matching.length" @click="hidden = applyToMatches(names, hidden, query, true)">Show {{ query.trim() ? 'matching' : 'all' }}</button>
        <button type="button" class="kd-btn sm" :disabled="!matching.length" @click="hidden = applyToMatches(names, hidden, query, false)">Hide {{ query.trim() ? 'matching' : 'all' }}</button>
      </div>
      <ul class="cf-list">
        <li v-for="c in matching" :key="c.name">
          <label><input type="checkbox" :checked="!hidden.includes(c.name)" :disabled="!hidden.includes(c.name) && shown <= 1" @change="toggle(c.name)" /> {{ c.name }} <span class="kd-help">{{ c.type }}</span></label>
        </li>
        <li v-if="!matching.length" class="kd-help">No column matches "{{ query }}".</li>
      </ul>
      <p class="kd-help cf-note">Only the grid changes. Kova still reads every column, so edits stay safe.</p>
    </div>
  </div>
</template>

<style scoped>
.cf { position: relative; }
.cf-pop { position: absolute; left: 0; top: calc(100% + 4px); z-index: 20; width: 300px; display: flex; flex-direction: column; gap: 6px; padding: 8px; border: 1px solid var(--border-strong); border-radius: var(--radius-sm); background: var(--surface); }
.cf-acts { display: flex; gap: 6px; }
.cf-list { list-style: none; margin: 0; padding: 0; max-height: 260px; overflow: auto; display: flex; flex-direction: column; gap: 2px; }
.cf-list label { display: flex; align-items: center; gap: 6px; font: 12px var(--font-mono); padding: 2px 2px; cursor: pointer; }
.cf-list .kd-help { margin-left: auto; font-family: var(--font-sans); }
.cf-note { margin: 0; }
</style>
