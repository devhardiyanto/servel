<script setup lang="ts">
// Seret melewati min - COLLAPSE_SLACK menutup panel (bila `collapsible`).
// Keyboard: panah ±16 px, Home = maks, End = min, Enter = tutup.
import { ref } from 'vue'

const props = withDefaults(
  defineProps<{
    width: number
    min: number
    max: number
    defaultWidth: number
    /** id panel yang diatur, untuk aria-controls. */
    controls: string
    label: string
    collapsible?: boolean
    /** Letak panel yang diubah lebarnya terhadap pemisah. */
    side?: 'left' | 'right'
  }>(),
  { collapsible: true, side: 'right' },
)
const emit = defineEmits<{ 'update:width': [value: number]; collapse: [] }>()

const COLLAPSE_SLACK = 80
const STEP = 16

const dragging = ref(false)
const willCollapse = ref(false)
let startX = 0
let startWidth = 0

function clamp(w: number): number {
  return Math.min(props.max, Math.max(props.min, Math.round(w)))
}

function onPointerDown(e: PointerEvent): void {
  if (e.button !== 0) return
  e.preventDefault()
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  dragging.value = true
  startX = e.clientX
  startWidth = props.width
}

function onPointerMove(e: PointerEvent): void {
  if (!dragging.value) return
  // Panel kanan: seret ke kiri = melebar. Panel kiri: sebaliknya.
  const dx = e.clientX - startX
  const raw = props.side === 'left' ? startWidth + dx : startWidth - dx
  willCollapse.value = props.collapsible && raw < props.min - COLLAPSE_SLACK
  emit('update:width', clamp(raw))
}

function onPointerUp(e: PointerEvent): void {
  if (!dragging.value) return
  ;(e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId)
  dragging.value = false
  if (willCollapse.value) {
    willCollapse.value = false
    emit('update:width', startWidth)
    emit('collapse')
  }
}

function onDoubleClick(): void {
  if (props.collapsible) emit('collapse')
  else emit('update:width', props.defaultWidth)
}

function onKey(e: KeyboardEvent): void {
  let next: number | null = null
  const grow = props.side === 'left' ? 'ArrowRight' : 'ArrowLeft'
  const shrink = props.side === 'left' ? 'ArrowLeft' : 'ArrowRight'
  if (e.key === grow) next = props.width + STEP
  else if (e.key === shrink) next = props.width - STEP
  else if (e.key === 'Home') next = props.max
  else if (e.key === 'End') next = props.min
  else if (e.key === 'Enter' && props.collapsible) {
    e.preventDefault()
    emit('collapse')
    return
  }
  if (next === null) return
  e.preventDefault()
  emit('update:width', clamp(next))
}
</script>

<template>
  <div
    class="ps"
    :class="{ 'ps--drag': dragging, 'ps--collapse': willCollapse }"
    role="separator"
    aria-orientation="vertical"
    tabindex="0"
    :aria-label="label"
    :aria-controls="controls"
    :aria-valuenow="width"
    :aria-valuemin="min"
    :aria-valuemax="max"
    :title="collapsible ? 'Drag to resize · double-click to hide' : 'Drag to resize · double-click to reset'"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @pointercancel="onPointerUp"
    @dblclick="onDoubleClick"
    @keydown="onKey"
  ></div>
</template>

<style scoped>
.ps {
  position: relative;
  flex: none;
  width: 7px;
  margin: 0 -3px;
  z-index: 2;
  cursor: col-resize;
  touch-action: none;
}
/* Garis tipis di tengah area seret, sebagai penanda. */
.ps::after {
  content: '';
  position: absolute;
  top: 0;
  bottom: 0;
  left: 3px;
  width: 1px;
  background: var(--border);
  transition: background var(--dur-fast) var(--ease), width var(--dur-fast) var(--ease);
}
.ps:hover::after,
.ps--drag::after { left: 2px; width: 3px; background: var(--accent); }
.ps--collapse::after { background: var(--amber); }
.ps:focus-visible { outline: none; }
.ps:focus-visible::after { left: 2px; width: 3px; background: var(--accent); }
@media (prefers-reduced-motion: reduce) {
  .ps::after { transition: none; }
}
</style>
