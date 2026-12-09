<script setup lang="ts">
// Dialog dasar Kova Database: scrim, judul, isi, kaki. Esc menutup, Tab
// berputar di dalam, fokus kembali ke pemicu setelah ditutup.
import { nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { trapTab, focusables } from '@/utils/focusTrap'

const props = withDefaults(defineProps<{ title: string; width?: string; role?: 'dialog' | 'alertdialog'; describedby?: string }>(), {
  width: '760px', role: 'dialog', describedby: undefined,
})
const emit = defineEmits<{ close: [] }>()
const el = ref<HTMLElement | null>(null)
const uid = `kd-dlg-${Math.random().toString(36).slice(2, 8)}`
const returnTo = document.activeElement instanceof HTMLElement ? document.activeElement : null

function key(e: KeyboardEvent): void {
  if (e.key === 'Escape') {
    e.preventDefault()
    e.stopPropagation()
    emit('close')
    return
  }
  if (el.value) trapTab(el.value, e)
}
onMounted(async () => {
  await nextTick()
  const root = el.value
  if (!root) return
  const first = root.querySelector<HTMLElement>('[data-autofocus]') ?? focusables(root).find((x) => !x.classList.contains('kd-close')) ?? focusables(root)[0]
  first?.focus()
  // Tombol tujuan masih nonaktif (mis. menunggu data): fokus ke dialog supaya Esc tetap jalan.
  if (!root.contains(document.activeElement)) root.focus()
})
onBeforeUnmount(() => {
  if (returnTo?.isConnected) returnTo.focus()
})
</script>

<template>
  <div class="ke-scrim kd-scrim" @mousedown.self="emit('close')">
    <div
      ref="el" class="kd-dlg" tabindex="-1" :role="props.role" aria-modal="true" :aria-labelledby="uid" :aria-describedby="describedby"
      :style="{ width: `min(${width}, 100%)` }" @keydown="key"
    >
      <div class="kd-dh">
        <slot name="lead" />
        <h2 :id="uid">{{ title }}</h2>
        <slot name="head" />
        <span class="kd-sp"></span>
        <button type="button" class="kd-ib kd-close" aria-label="Close" title="Close (Esc)" @click="emit('close')">
          <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8" /></svg>
        </button>
      </div>
      <slot />
      <div v-if="$slots.foot" class="kd-df"><slot name="foot" /></div>
    </div>
  </div>
</template>
