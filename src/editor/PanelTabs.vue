<script setup lang="ts">
// Baris tab panel bawah. Panah, Home, dan End memindah tab; fokus tetap di baris ini.
// Alat tiap panel (filter, pemilih terminal) dipasang ke `#ke-ptools` lewat Teleport.
import { ref } from 'vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import SevIcon from './SevIcon.vue'

type PanelTab = 'problems' | 'output' | 'terminal'
const props = defineProps<{ tab: PanelTab; errors: number; warnings: number }>()
const emit = defineEmits<{ show: [tab: PanelTab, focus?: boolean]; hide: [] }>()
const TABS: { id: PanelTab; label: string }[] = [
  { id: 'problems', label: 'Problems' }, { id: 'output', label: 'Output' }, { id: 'terminal', label: 'Terminal' },
]
const row = ref<HTMLElement | null>(null)

function key(e: KeyboardEvent): void {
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
  <div class="ke-prow">
    <div ref="row" class="ke-ptabs" role="tablist" aria-label="Panel" @keydown="key">
      <button
        v-for="t in TABS" :key="t.id" type="button" role="tab" class="ke-pt" :aria-selected="tab === t.id" :tabindex="tab === t.id ? 0 : -1"
        :aria-label="t.id === 'problems' && (errors || warnings) ? `Problems, ${errors} errors, ${warnings} warnings` : undefined" @click="emit('show', t.id)"
      >
        {{ t.label }}
        <template v-if="t.id === 'problems'">
          <span v-if="errors" class="ke-pn"><SevIcon kind="error" />{{ errors }}</span>
          <span v-if="warnings" class="ke-pn"><SevIcon kind="warning" />{{ warnings }}</span>
        </template>
      </button>
    </div>
    <div id="ke-ptools" class="ke-ptools"></div>
    <button type="button" class="ke-ib" aria-label="Hide panel" title="Hide panel" @click="emit('hide')"><UiIcon name="close" /></button>
  </div>
</template>

<style scoped>
/* Panel sempit: alat di kanan ikut memakai lebar ini (@container di tiap panel). */
.ke-prow { container: ke-prow / inline-size; height: 32px; flex: none; display: flex; align-items: center; gap: 4px; padding: 0 6px 0 14px; }
.ke-ptabs { flex: none; display: flex; align-items: center; gap: 18px; }
.ke-ptools { flex: 1; min-width: 0; display: flex; align-items: center; justify-content: flex-end; gap: 2px; }
.ke-pt { height: 32px; padding: 0; border: 0; background: none; color: var(--muted); font: 12px var(--font-sans); cursor: pointer; display: inline-flex; align-items: center; gap: 6px; }
.ke-pt:hover { color: var(--text); }
.ke-pt[aria-selected="true"] { color: var(--text); box-shadow: inset 0 -2px 0 var(--accent); }
.ke-pt:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
@container ke-prow (max-width: 440px) { .ke-ptabs { gap: 10px; } }
.ke-pn { display: inline-flex; align-items: center; gap: 3px; color: var(--text); }
</style>
