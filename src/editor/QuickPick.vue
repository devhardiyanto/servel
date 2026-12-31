<script setup lang="ts">
// Kotak Quick Open / palet / pilihan (encoding, task, code action).
// Induk menghitung daftar dari teks; komponen ini hanya tampilan dan keyboard.
import { nextTick, onMounted, ref, watch } from 'vue'
import UiIcon, { type IconName } from '@/components/ui/UiIcon.vue'
import FileIcon from './FileIcon.vue'

/** `file`: nama file untuk ikon; `group`: judul kelompok di atas item pertamanya. */
export interface PickItem { file?: string; group?: string; label: string; detail?: string; keys?: string; id?: string; kind?: string; icon?: IconName; /** Item yang tidak bisa dibuka. */ muted?: boolean; run?: () => void | Promise<void> }

const props = defineProps<{ items: PickItem[]; placeholder: string; label: string; busy?: boolean; empty: string; hint?: boolean }>()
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
      <div class="qp-in"><UiIcon name="search" /><input
        ref="input" v-model="text" class="qp-i" spellcheck="false" role="combobox" aria-expanded="true" aria-controls="qp-list"
        :aria-activedescendant="items.length ? `qp-o-${sel}` : undefined" :aria-label="label" :placeholder="placeholder" @keydown="key"
      /></div>
      <ul id="qp-list" ref="list" class="qp-l" role="listbox" :aria-label="label">
        <template v-for="(it, i) in items" :key="(it.id ?? it.label) + (it.detail ?? '') + i">
        <li v-if="it.group && it.group !== items[i - 1]?.group" class="qp-g" role="presentation">{{ it.group }}</li>
        <li
          :id="`qp-o-${i}`" role="option" :aria-selected="i === sel"
          :class="{ on: i === sel, off: it.muted }" @mousedown.prevent="emit('pick', it)" @mousemove="sel = i"
        >
          <span v-if="it.kind" class="kd">{{ it.kind }}</span>
          <UiIcon v-if="it.icon" :name="it.icon" />
          <FileIcon v-if="it.file" :name="it.file" />
          <span class="l">{{ it.label }}</span><span v-if="it.detail" class="d">{{ it.detail }}</span><span v-if="it.keys" class="k">{{ it.keys }}</span>
        </li>
        </template>
        <li v-if="!items.length" class="none" role="presentation">{{ busy ? 'Loading…' : empty }}</li>
      </ul>
      <p v-if="hint" class="qp-h">Type <kbd>&gt;</kbd> for commands, <kbd>@</kbd> for symbols, <kbd>:</kbd> for a line.</p>
    </div>
  </div>
</template>

<style scoped>
/* Kode di belakangnya tetap terbaca; klik di luar kotak menutup. */
.ke-scrim.qp-scrim { align-items: flex-start; background: none; }
.qp { margin-top: 40px; width: min(560px, calc(100% - 32px)); background: var(--surface2); border: 1px solid var(--border-strong); border-radius: 8px; box-shadow: var(--shadow-md); padding: 6px; }
.qp-in { height: 30px; box-sizing: border-box; display: flex; align-items: center; gap: 6px; padding: 0 8px; border-radius: 6px; border: 1px solid var(--accent); background: var(--bg); color: var(--muted); }
.qp-i { flex: 1; min-width: 0; height: 28px; padding: 0; border: 0; background: none; color: var(--text); font: 13px var(--font-sans); outline: none; }
.qp-l { list-style: none; margin: 4px 0 0; padding: 0; max-height: 400px; overflow: auto; }
.qp-l li { display: flex; align-items: center; gap: 8px; height: 28px; padding: 0 8px; border-radius: 6px; cursor: pointer; white-space: nowrap; }
.qp-l li.on { background: var(--surface3); }
.qp-l li.qp-g { height: auto; margin-top: 4px; padding: 8px 8px 2px; border-top: 1px solid var(--border); border-radius: 0; color: var(--faint); font-size: 12px; cursor: default; }
.qp-l .l { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
.qp-l .kd { flex: none; width: 64px; color: var(--muted); font-size: 11px; }
.qp-l .d { flex: 0 1 auto; min-width: 90px; max-width: 60%; margin-left: auto; overflow: hidden; text-overflow: ellipsis; text-align: right; color: var(--faint); font-size: 12px; }
.qp-l li.on .d { color: var(--muted); }
.qp-l .k { flex: none; margin-left: auto; color: var(--faint); font: 12px var(--font-mono); }
.qp-l .d + .k { margin-left: 0; }
.qp-l li.off .l { color: var(--faint); }
.qp-l li.off :deep(svg) { color: var(--amber); }
.qp-l li.none { color: var(--muted); cursor: default; white-space: normal; height: auto; padding: 8px; }
.qp-h { margin: 0; padding: 6px 8px 4px; color: var(--muted); font-size: 12px; }
.qp-h kbd { padding: 0 4px; border: 1px solid var(--border-strong); border-radius: 4px; background: var(--bg); font: 11px var(--font-mono); }
</style>
