<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import type { Column, RowsQuery } from '../api'
import { findMatches, markedCells, nextMatch, replacements, searchType } from '../tableSearch'
import type DataGrid from './DataGrid.vue'
import Icon from './Icon.vue'

type Search = NonNullable<RowsQuery['search']>
const props = defineProps<{
  grid: InstanceType<typeof DataGrid> | null
  columns: Column[]
  selected: number[]
  activeColumn?: number
  applied?: Search
  initial: string
  total: number | null
  rows: number
  busy: boolean
  running: boolean
  readOnly: boolean
  modal: boolean
  error: string
}>()
const emit = defineEmits<{ apply: [query?: Search]; stop: []; dismiss: [] }>()
const input = ref<HTMLInputElement>()
const host = ref<HTMLElement>()
const text = ref(props.initial)
// Tersembunyi sampai Ctrl F atau tombol Search (OT-04); tetap terlihat selama dipakai.
const open = ref(!!props.initial)
const visible = computed(() => open.value || !!text.value || !!props.applied || !!props.error)
const highlight = ref(false)
const sensitive = ref(false)
const current = ref(0)
const picking = ref(false)
const replacing = ref(false)
const replacement = ref('')
const scope = ref('matched')
const syntaxKey = 'kova.db.hideSearchSyntax'
const syntax = ref(localStorage.getItem(syntaxKey) !== '1')
watch(syntax, show => localStorage.setItem(syntaxKey, show ? '0' : '1'))

const all = computed(() => props.columns.filter(c => searchType(c.type) !== 'skip'))
const defaults = computed(() => all.value.filter(c => searchType(c.type) === 'text').map(c => c.name))
const chosen = ref<string[] | null>(null)
const names = computed({
  get: () => chosen.value ?? defaults.value,
  set: (value: string[]) => { chosen.value = value },
})
watch(() => props.applied, value => {
  if (value?.columns.length) chosen.value = [...value.columns]
}, { immediate: true })
const columnLabel = computed(() => chosen.value ? names.value.join(', ') || 'None' : 'Text')
const matches = computed(() => highlight.value && text.value
  ? findMatches(props.grid?.searchCells(names.value) ?? [], text.value, sensitive.value) : [])
watch(matches, () => { current.value = 0 })
const marks = computed(() => markedCells(matches.value, current.value))
watch(marks, () => nextTick(() => props.grid?.revealMatch()))
async function show() {
  open.value = true
  await nextTick()
  input.value?.focus()
  input.value?.select()
}
defineExpose({ marks, show })

function move(reverse: boolean) {
  if (matches.value.length) current.value = nextMatch(current.value, matches.value.length, reverse)
}
function submit(e: KeyboardEvent) {
  if (highlight.value) move(e.shiftKey)
  else if (text.value.trim() && !names.value.length) picking.value = true
  else if (!props.busy) {
    emit('apply', text.value.trim() ? { text: text.value, columns: chosen.value ? names.value : [] } : undefined)
  }
}
function clear() {
  if (picking.value) { picking.value = false; input.value?.focus(); return }
  if (props.running) emit('stop')
  text.value = ''
  replacing.value = false
  open.value = false
  emit('dismiss')
  if (props.applied) emit('apply')
}
function keydown(e: KeyboardEvent) {
  if (!host.value?.isConnected || props.modal || e.isComposing || document.querySelector('.ke-scrim')) return
  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === 'f') {
    e.preventDefault()
    void show()
  } else if (e.key === 'F3' && highlight.value) {
    e.preventDefault()
    move(e.shiftKey)
  } else if (e.key === 'Escape' && visible.value && (picking.value || e.target === input.value || (text.value && !(e.target instanceof HTMLInputElement)))) {
    e.preventDefault()
    clear()
  }
}
onMounted(() => window.addEventListener('keydown', keydown))
onBeforeUnmount(() => window.removeEventListener('keydown', keydown))

const targets = computed(() => matches.value.filter(m => m.editable && (
  scope.value === 'matched' || (scope.value === 'selected' ? props.selected.includes(m.row) && m.col === props.activeColumn : 'column:' + m.name === scope.value)
)))
function replace(all: boolean) {
  if (props.readOnly || props.busy) return
  const list = targets.value
  if (!list.length) return
  const target = list.find(m => m === matches.value[current.value]) ?? list[0]
  props.grid?.replaceCells(replacements(all ? list : [target], replacement.value))
}
watch(text, () => emit('dismiss'))
watch(() => props.readOnly, locked => { if (locked) replacing.value = false })
</script>

<template>
  <div ref="host" class="ts-host"><div v-if="visible" class="ts">
    <div class="ts-line">
      <div class="ts-field">
        <Icon name="search" />
        <input ref="input" v-model="text" aria-label="Search table rows" placeholder="Search · Ctrl F" :aria-invalid="!!error"
          spellcheck="false" @keydown.enter.prevent="submit" />
        <span v-if="highlight && text" class="kd-help" role="status">{{ matches.length ? current + 1 : 0 }} of {{ matches.length }}</span>
        <span v-else-if="applied" class="kd-help" role="status" :title="'Filtered by ' + applied.text">{{ total ?? rows }} {{ total === null ? 'on page' : 'rows' }}</span>
        <template v-if="highlight">
          <button type="button" class="kd-ib" title="Previous match (Shift F3)" aria-label="Previous match" :disabled="!matches.length" @click="move(true)"><Icon name="up" /></button>
          <button type="button" class="kd-ib" title="Next match (F3)" aria-label="Next match" :disabled="!matches.length" @click="move(false)"><Icon name="down" /></button>
          <button type="button" class="ts-aa" :aria-pressed="sensitive" title="Match case" aria-label="Match case" @click="sensitive = !sensitive">Aa</button>
        </template>
        <button type="button" class="kd-ib" :aria-label="text || applied ? 'Clear search' : 'Close search'" title="Close (Esc)" @click="clear"><Icon name="x" :size="12" /></button>
      </div>
      <div class="kd-seg" role="group" aria-label="Search mode">
        <button type="button" :aria-pressed="!highlight" @click="highlight = false; replacing = false">Filter rows</button>
        <button type="button" :aria-pressed="highlight" @click="highlight = true">Highlight</button>
      </div>
      <button class="kd-btn sm ts-columns" :title="names.join(', ')" :aria-expanded="picking" @click="picking = !picking"><span>Columns: {{ columnLabel }}</span><Icon name="down" :size="12" /></button>
      <button class="kd-btn sm" :aria-pressed="replacing" :disabled="readOnly" title="Replace in loaded rows" @click="replacing = !replacing; highlight = true">Replace</button>
      <button v-if="running" class="kd-btn sm danger" @click="emit('stop')">Stop</button>
      <button v-if="!syntax" class="kd-btn sm quiet" @click="syntax = true">Syntax</button>
    </div>
    <div v-if="error" class="ts-error" role="alert">{{ error }}</div>
    <div v-if="highlight && applied" class="ts-line kd-help">Highlighting this page · Filtered by {{ applied.text }}
      <button class="kd-btn sm quiet" @click="emit('apply')">Remove filter</button>
    </div>
    <div v-if="picking" class="ts-line ts-pick">
      <button class="kd-btn sm" @click="chosen = null">Text columns</button>
      <label v-for="c in all" :key="c.name"><input v-model="names" type="checkbox" :value="c.name" /> {{ c.name }} <span class="kd-help">{{ c.type }}</span></label>
      <span v-if="!names.length" class="kd-help">Select at least one column.</span>
      <button class="kd-btn sm" @click="picking = false; input?.focus()">Done</button>
    </div>
    <div v-if="replacing" class="ts-line">
      <label>Replace with <input v-model="replacement" class="kd-input mono" @keydown.enter.prevent="replace(false)" @keydown.esc.stop="clear" /></label>
      <label>In <select v-model="scope" class="kd-input">
        <option value="matched">Matched cells</option><option value="selected">Selected cells</option>
        <option v-for="name in names" :key="name" :value="'column:' + name">Column {{ name }}</option>
      </select></label>
      <button class="kd-btn sm" :disabled="busy || !targets.length" @click="replace(false)">Replace</button>
      <button class="kd-btn sm" :disabled="busy || !targets.length" @click="replace(true)">Replace all ({{ targets.length }})</button>
      <span v-if="scope === 'selected'" class="kd-help">Only the active column in selected rows.</span>
      <span class="kd-help">Changes go to the pending list. Nothing is written until Save changes.</span>
    </div>
    <div v-if="syntax" class="ts-line kd-help ts-syntax">
      <b>Syntax</b><span><code>^INV</code> starts with</span><span><code>$-04</code> ends with</span>
      <span><code>~void</code> not containing</span><span><code>=open</code> exact</span><span><code>&gt;100</code> compare</span>
      <code>NULL</code><span><code>TODAY 2026-12</code> dates</span><span><code>a b</code> both</span><span><code>a, b</code> either</span>
      <button class="kd-ib" aria-label="Hide syntax" title="Hide" @click="syntax = false"><Icon name="x" :size="12" /></button>
    </div>
  </div></div>
</template>

<style scoped>
.ts-host { display: contents; }
.ts { border-bottom: 1px solid var(--border); font-size: 12px; }
.ts-line { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 5px 12px; }
.ts-field, label { display: flex; align-items: center; gap: 4px; }
.ts-field { flex: 0 1 320px; height: 28px; padding: 0 7px; border-radius: var(--radius-xs); border: 1px solid var(--border-strong); background: var(--bg); color: var(--muted); white-space: nowrap; }
.ts-field:focus-within { border-color: var(--accent); }
.ts-field input { flex: 1; min-width: 70px; padding: 0; background: transparent; border: 0; outline: none; color: var(--text); font: 12px var(--font-mono); }
.ts-field .kd-ib { width: 20px; height: 20px; }
.ts-aa { height: 20px; padding: 0 5px; border: 1px solid var(--border-strong); border-radius: 4px; background: none; color: var(--muted); font: 11px var(--font-sans); }
.ts-aa[aria-pressed=true] { color: var(--accent); border-color: var(--accent); }
.ts-aa:focus-visible { outline: 2px solid var(--accent); }
.ts .kd-btn[aria-pressed=true] { color: var(--accent); background: color-mix(in srgb, var(--accent) 10%, transparent); border-color: var(--accent); }
.ts-columns span { max-width: 160px; overflow: hidden; text-overflow: ellipsis; }
.ts-pick { max-height: 124px; overflow: auto; }
.ts label .kd-input { width: 150px; height: 26px; }
.ts-syntax { gap: 12px; font-size: 11px; padding-block: 0 3px; }
.ts-syntax code { padding: 1px 5px; border: 1px solid var(--border); border-radius: 3px; background: var(--surface2); color: var(--text); font-family: var(--font-mono); }
.ts-syntax .kd-ib { margin-left: auto; }
.ts-error { padding: 4px 12px; color: var(--red); }
</style>
