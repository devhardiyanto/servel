<script setup lang="ts">
// New connection langkah 1 (KD-C2): kategori di kiri, cari lintas kategori,
// kartu per tipe. Panah memindah pilihan, Enter lanjut, Esc menutup.
import { computed, nextTick, ref, watch } from 'vue'
import { db } from '../store'
import Modal from './Modal.vue'
import Icon from './Icon.vue'
import { CATEGORIES, DB_TYPES, filterTypes, type DbType, type TypeCategory } from '../connections'
import type { DbKind } from '../api'

const emit = defineEmits<{ pick: [kind: DbKind]; close: [] }>()
const cat = ref<TypeCategory | 'all'>('all')
const query = ref('')
const picked = ref<string>('mysql')
const grid = ref<HTMLElement | null>(null)

const shown = computed(() => filterTypes(cat.value, query.value))
const current = computed<DbType | null>(() => DB_TYPES.find((t) => t.id === picked.value) ?? null)
const count = (id: TypeCategory | 'all') => (id === 'all' ? DB_TYPES.length : DB_TYPES.filter((t) => t.category === id).length)

watch(shown, (list) => {
  if (!list.some((t) => t.id === picked.value)) picked.value = list.find((t) => t.available)?.id ?? list[0]?.id ?? ''
})

function cardKey(e: KeyboardEvent): void {
  const list = shown.value
  const i = list.findIndex((t) => t.id === picked.value)
  const cols = 3
  let j = i
  if (e.key === 'ArrowRight') j = i + 1
  else if (e.key === 'ArrowLeft') j = i - 1
  else if (e.key === 'ArrowDown') j = i + cols
  else if (e.key === 'ArrowUp') j = i - cols
  else if (e.key === 'Enter') { e.preventDefault(); go(); return }
  else return
  e.preventDefault()
  j = Math.max(0, Math.min(list.length - 1, j))
  picked.value = list[j].id
  void nextTick(() => grid.value?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus())
}

function searchKey(e: KeyboardEvent): void {
  if (e.key === 'Enter') { e.preventDefault(); go() }
  else if (e.key === 'ArrowDown') { e.preventDefault(); grid.value?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus() }
}

function go(): void {
  const t = current.value
  if (t?.available && t.kind) emit('pick', t.kind)
}
</script>

<template>
  <Modal title="New connection" @close="emit('close')">
    <template #head><span class="kd-help">Step 1 of 2 · Manual</span>
      <button class="kd-btn sm" type="button" @click="db.dialog = { kind: 'env' }">Add connection from env…</button>
      <span class="kd-sp"></span>
      <label class="tp-search">
        <Icon name="search" />
        <input v-model="query" data-autofocus type="text" spellcheck="false" :placeholder="`Search ${DB_TYPES.length} types`" aria-label="Search database types" @keydown="searchKey" />
      </label></template>
    <div class="tp">
      <nav class="tp-cat" aria-label="Categories">
        <button
          v-for="c in CATEGORIES" :key="c.id" type="button" :aria-pressed="cat === c.id" :class="{ on: cat === c.id }"
          @click="cat = c.id; query = ''"
        >{{ c.label }}<span>{{ count(c.id) }}</span></button>
      </nav>
      <div class="tp-main">
        <div v-if="shown.length" ref="grid" class="tp-grid" role="radiogroup" aria-label="Database type" @keydown="cardKey">
          <button
            v-for="t in shown" :key="t.id" type="button" role="radio" class="tp-ty" :class="{ on: picked === t.id, later: !t.available }"
            :aria-checked="picked === t.id" :tabindex="picked === t.id ? 0 : -1" :aria-disabled="!t.available || undefined"
            :title="t.available ? undefined : 'Coming in a later version'" @click="picked = t.id" @dblclick="go"
          >
            <span class="ini" aria-hidden="true">{{ t.initials }}</span>
            <span class="nm"><b>{{ t.label }}</b><span>{{ t.available ? t.hint : 'Coming in a later version' }}</span></span>
          </button>
        </div>
        <p v-else class="kd-help tp-none">No database type matches "{{ query }}".</p>
      </div>
    </div>
    <template #foot>
      <span class="kd-help">Faded types are planned. "Kova service" means Kova can start it for you.</span>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn quiet" @click="emit('close')">Cancel</button>
      <button type="button" class="kd-btn pri" :disabled="!current?.available" @click="go">
        {{ current?.available ? `Continue with ${current.label}` : 'Continue' }}
      </button>
    </template>
  </Modal>
</template>

<style scoped>
.tp { flex: 1; min-height: 0; display: flex; overflow: hidden; }
.tp-cat { width: 176px; flex: none; border-right: 1px solid var(--border); padding: 10px 8px; display: flex; flex-direction: column; gap: 2px; }
.tp-cat button { height: 30px; border: 0; border-radius: var(--radius-xs); background: none; color: var(--muted); text-align: left; padding: 0 10px; display: flex; align-items: center; justify-content: space-between; font: 13px var(--font-sans); }
.tp-cat button.on { background: var(--surface2); color: var(--text); }
.tp-cat button:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.tp-cat button span { font: 11px var(--font-mono); color: var(--faint); }
.tp-main { flex: 1; min-width: 0; display: flex; flex-direction: column; padding: 12px 14px; gap: 10px; overflow: auto; }
.tp-search { width: 220px; display: flex; align-items: center; gap: 6px; height: 30px; padding: 0 10px; border-radius: var(--radius-xs); border: 1px solid var(--border-strong); background: var(--bg); color: var(--muted); }
.tp-search:focus-within { outline: 2px solid var(--accent); outline-offset: -1px; }
.tp-search input { flex: 1; min-width: 0; border: 0; background: none; color: var(--text); font: 13px var(--font-sans); outline: none; height: 28px; }
.tp-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; align-content: start; }
.tp-ty { display: flex; align-items: center; gap: 10px; height: 54px; padding: 0 12px; border-radius: var(--radius-sm); border: 1px solid var(--border-strong); background: var(--bg); color: var(--text); text-align: left; font: inherit; }
.tp-ty:hover { border-color: color-mix(in srgb, var(--accent) 50%, transparent); }
.tp-ty.on { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); background: color-mix(in srgb, var(--accent) 6%, transparent); }
.tp-ty:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.tp-ty.later { opacity: .55; }
.tp-ty .ini { width: 30px; height: 30px; border-radius: var(--radius-xs); background: var(--surface3); display: flex; align-items: center; justify-content: center; font: 700 11px var(--font-sans); flex: none; }
.tp-ty .nm { display: flex; flex-direction: column; min-width: 0; }
.tp-ty .nm b { font-weight: 600; font-size: 13px; }
.tp-ty .nm span { font-size: 11.5px; color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.tp-none { padding: 12px 0; }
@media (max-width: 720px) { .tp-cat { display: none; } .tp-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
</style>
