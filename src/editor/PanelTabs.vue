<script setup lang="ts">
// Baris tab panel bawah. Panah, Home, dan End memindah tab; fokus tetap di baris ini.
import { ref } from 'vue'

type PanelTab = 'problems' | 'output' | 'terminal'
const props = defineProps<{ tab: PanelTab; problems: number }>()
const emit = defineEmits<{ show: [tab: PanelTab, focus?: boolean]; hide: [] }>()
const TABS: { id: PanelTab; label: string }[] = [
  { id: 'problems', label: 'Problems' }, { id: 'output', label: 'Output' }, { id: 'terminal', label: 'Terminal' },
]
const row = ref<HTMLElement | null>(null)

function key(e: KeyboardEvent): void {
  if (!(e.target instanceof HTMLElement) || e.target.getAttribute('role') !== 'tab') return
  const n = TABS.length
  const i = TABS.findIndex((t) => t.id === props.tab)
  let j = -1
  if (e.key === 'ArrowRight') j = (i + 1) % n
  else if (e.key === 'ArrowLeft') j = (i - 1 + n) % n
  else if (e.key === 'Home') j = 0
  else if (e.key === 'End') j = n - 1
  if (j < 0) return
  e.preventDefault()
  emit('show', TABS[j].id, false)
  row.value?.querySelectorAll<HTMLElement>('[role="tab"]')[j]?.focus()
}
</script>

<template>
  <div ref="row" class="ke-ptabs" role="tablist" aria-label="Panel" @keydown="key">
    <button v-for="t in TABS" :key="t.id" type="button" role="tab" class="ke-pt" :aria-selected="tab === t.id" :tabindex="tab === t.id ? 0 : -1" @click="emit('show', t.id)">
      {{ t.label }}<span v-if="t.id === 'problems' && problems" class="ke-pn">{{ problems }}</span>
    </button>
    <span class="sp"></span>
    <button type="button" class="ke-pclose" aria-label="Hide panel" title="Hide panel" @click="emit('hide')">×</button>
  </div>
</template>

<style scoped>
.ke-ptabs { height: 30px; flex: none; display: flex; align-items: center; gap: 2px; padding: 0 8px; }
.ke-ptabs .sp { flex: 1; }
.ke-pt { height: 24px; padding: 0 10px; border: 0; border-radius: 4px; background: none; color: var(--muted); font: 600 11px var(--font-sans); text-transform: uppercase; letter-spacing: .04em; cursor: pointer; display: inline-flex; align-items: center; gap: 6px; }
.ke-pt[aria-selected="true"] { color: var(--text); box-shadow: inset 0 -1px 0 var(--accent); }
.ke-pt:focus-visible, .ke-pclose:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ke-pn { min-width: 16px; padding: 0 4px; border-radius: 8px; background: var(--surface3); color: var(--text); font-size: 10px; text-align: center; }
.ke-pclose { width: 24px; height: 24px; border: 0; border-radius: 4px; background: none; color: var(--muted); cursor: pointer; font-size: 14px; }
.ke-pclose:hover { background: var(--surface2); color: var(--text); }
</style>
