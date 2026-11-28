<script setup lang="ts">
// Kotak Quick Open / palet / pilihan (encoding, task, code action).
// Induk menghitung daftar dari teks; komponen ini hanya tampilan dan keyboard.
import { nextTick, onMounted, ref, watch } from 'vue'

export interface PickItem { label: string; detail?: string; keys?: string; id?: string; kind?: string; run?: () => void | Promise<void> }

const props = defineProps<{ items: PickItem[]; placeholder: string; label: string; busy?: boolean; empty: string }>()
const text = defineModel<string>({ required: true })
const emit = defineEmits<{ pick: [item: PickItem]; close: [] }>()
const sel = ref(0)
const input = ref<HTMLInputElement | null>(null)
const list = ref<HTMLElement | null>(null)

watch(() => props.items, () => { sel.value = Math.min(sel.value, Math.max(0, props.items.length - 1)) })
watch(text, () => { sel.value = 0 })
watch(sel, () => void nextTick(() => list.value?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' })))

function key(e: KeyboardEvent): void {
  const n = props.items.length
  if (e.key === 'ArrowDown') { e.preventDefault(); if (n) sel.value = (sel.value + 1) % n }
  else if (e.key === 'ArrowUp') { e.preventDefault(); if (n) sel.value = (sel.value - 1 + n) % n }
  else if (e.key === 'PageDown') { e.preventDefault(); sel.value = Math.min(n - 1, sel.value + 10) }
  else if (e.key === 'PageUp') { e.preventDefault(); sel.value = Math.max(0, sel.value - 10) }
  else if (e.key === 'Enter') { e.preventDefault(); const it = props.items[sel.value]; if (it) emit('pick', it) }
  else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); emit('close') }
}
onMounted(() => input.value?.focus())
defineExpose({ focus: () => input.value?.focus() })
</script>

<template>
  <div class="ke-scrim qp-scrim" @mousedown.self="emit('close')">
    <div class="qp" role="dialog" :aria-label="label">
      <input
        ref="input" v-model="text" class="qp-i" spellcheck="false" role="combobox" aria-expanded="true" aria-controls="qp-list"
        :aria-activedescendant="items.length ? `qp-o-${sel}` : undefined" :aria-label="label" :placeholder="placeholder" @keydown="key"
      />
      <ul id="qp-list" ref="list" class="qp-l" role="listbox" :aria-label="label">
        <li
          v-for="(it, i) in items" :id="`qp-o-${i}`" :key="(it.id ?? it.label) + (it.detail ?? '') + i" role="option" :aria-selected="i === sel"
          :class="{ on: i === sel }" @mousedown.prevent="emit('pick', it)" @mousemove="sel = i"
        >
          <span v-if="it.kind" class="kd">{{ it.kind }}</span>
          <span class="l">{{ it.label }}</span><span v-if="it.detail" class="d">{{ it.detail }}</span><span v-if="it.keys" class="k">{{ it.keys }}</span>
        </li>
        <li v-if="!items.length" class="none" role="presentation">{{ busy ? 'Loading…' : empty }}</li>
      </ul>
    </div>
  </div>
</template>

<style scoped>
.qp-scrim { align-items: flex-start; }
.qp { margin-top: 40px; width: min(600px, calc(100% - 32px)); background: var(--surface2); border: 1px solid var(--border-strong); border-radius: 8px; box-shadow: var(--shadow-md); padding: 6px; }
.qp-i { width: 100%; box-sizing: border-box; height: 30px; padding: 0 10px; border-radius: 6px; border: 1px solid var(--accent); background: var(--bg); color: var(--text); font: 13px var(--font-sans); outline: none; }
.qp-l { list-style: none; margin: 6px 0 0; padding: 0; max-height: 400px; overflow: auto; }
.qp-l li { display: flex; align-items: center; gap: 10px; height: 28px; padding: 0 10px; border-radius: 4px; cursor: pointer; white-space: nowrap; }
.qp-l li.on { background: var(--surface3); box-shadow: inset 2px 0 0 var(--accent); }
.qp-l .l { flex: none; }
.qp-l .kd { flex: none; width: 64px; color: var(--muted); font-size: 11px; }
.qp-l .d { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; color: var(--muted); font-size: 12px; }
.qp-l .k { margin-left: auto; color: var(--muted); font-size: 12px; }
.qp-l li.none { color: var(--muted); cursor: default; white-space: normal; height: auto; padding: 8px 10px; }
</style>
