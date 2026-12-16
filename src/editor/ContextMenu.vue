<script setup lang="ts">
// Menu konteks kecil untuk Kova Editor (Explorer, tab, status bar).
// Panah atas/bawah memindah fokus, Enter menjalankan, Esc menutup.
import { nextTick, onMounted, ref } from 'vue'

/** `icon`: nama ikon untuk slot `icon`; `danger`: aksi merusak (merah). */
export interface MenuItem { label: string; keys?: string; run?: () => void | Promise<void>; disabled?: boolean; sep?: boolean; icon?: string; danger?: boolean }

/** `title`: judul kecil yang terlihat di atas item. */
const props = defineProps<{ items: MenuItem[]; x: number; y: number; label?: string; title?: string }>()
const emit = defineEmits<{ close: [] }>()
const el = ref<HTMLElement | null>(null)
const pos = ref({ left: props.x, top: props.y })

function buttons(): HTMLButtonElement[] {
  return Array.from(el.value?.querySelectorAll<HTMLButtonElement>('button:not([disabled])') ?? [])
}
function move(d: number): void {
  const list = buttons()
  if (!list.length) return
  const i = list.indexOf(document.activeElement as HTMLButtonElement)
  list[(i + d + list.length) % list.length].focus()
}
function key(e: KeyboardEvent): void {
  if (e.key === 'ArrowDown') { e.preventDefault(); move(1) }
  else if (e.key === 'ArrowUp') { e.preventDefault(); move(-1) }
  else if (e.key === 'Home') { e.preventDefault(); buttons()[0]?.focus() }
  else if (e.key === 'End') { e.preventDefault(); buttons().pop()?.focus() }
  else if (e.key === 'Escape' || e.key === 'Tab') { e.preventDefault(); e.stopPropagation(); emit('close') }
}
function pick(it: MenuItem): void {
  if (it.disabled) return
  emit('close')
  void it.run?.()
}
onMounted(async () => {
  await nextTick()
  const r = el.value?.getBoundingClientRect()
  if (r) {
    // Tetap di dalam jendela.
    pos.value = { left: Math.max(4, Math.min(props.x, window.innerWidth - r.width - 4)), top: Math.max(4, Math.min(props.y, window.innerHeight - r.height - 4)) }
  }
  buttons()[0]?.focus()
})
</script>

<template>
  <div class="km-scrim" @mousedown.self="emit('close')" @contextmenu.prevent.self="emit('close')">
    <div ref="el" class="km" role="menu" :aria-label="label ?? 'Menu'" :style="{ left: pos.left + 'px', top: pos.top + 'px' }" @keydown="key">
      <div v-if="title" class="km-title">{{ title }}</div>
      <template v-for="(it, i) in items" :key="i">
        <div v-if="it.sep" class="km-sep" role="separator"></div>
        <button v-else type="button" role="menuitem" class="km-item" :class="{ danger: it.danger }" :disabled="it.disabled" @click="pick(it)">
          <span v-if="$slots.icon" class="km-ic"><slot name="icon" :item="it" /></span><span>{{ it.label }}</span><span v-if="it.keys" class="km-k">{{ it.keys }}</span>
        </button>
      </template>
    </div>
  </div>
</template>

<style scoped>
.km-scrim { position: fixed; inset: 0; z-index: 70; }
.km { position: fixed; min-width: 200px; padding: 4px; background: var(--surface2); border: 1px solid var(--border-strong); border-radius: 8px; box-shadow: var(--shadow-md); }
.km-item { display: flex; align-items: center; gap: 24px; width: 100%; height: 26px; padding: 0 10px; border: 0; border-radius: 4px; background: none; color: var(--text); font: 13px var(--font-sans); text-align: left; cursor: pointer; white-space: nowrap; }
.km-item:hover:not(:disabled), .km-item:focus-visible { background: var(--surface3); outline: none; }
.km-item:focus-visible { box-shadow: inset 0 0 0 1px var(--accent); }
.km-item:disabled { color: var(--faint); cursor: default; }
.km-item.danger:not(:disabled) { color: var(--red); }
.km-ic { display: inline-flex; width: 14px; margin-right: -16px; color: var(--muted); }
.km-item.danger .km-ic { color: inherit; }
.km-k { margin-left: auto; color: var(--muted); font-size: 12px; }
.km-title { padding: 4px 10px 2px; color: var(--muted); font: 12px var(--font-sans); }
.km-sep { height: 1px; margin: 4px 6px; background: var(--border); }
</style>
