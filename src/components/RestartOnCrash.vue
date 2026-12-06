<script setup lang="ts">
// Saklar "Restart after a crash" (canvas NA4), untuk project dan service.
// Kova menyalakan lagi yang mati sendiri, paling banyak 3 kali dalam 5 menit.
import UiToggle from '@/components/ui/UiToggle.vue'

defineProps<{ on: boolean; subject: string; detail: string }>()
const emit = defineEmits<{ toggle: [] }>()
</script>

<template>
  <section class="roc" aria-labelledby="roc-title">
    <div class="roc-row">
      <UiToggle size="sm" :label="`Restart ${subject} after a crash`" :on="on" @click="emit('toggle')" />
      <span id="roc-title">Restart after a crash</span>
    </div>
    <p class="roc-dim">{{ on ? detail : `When ${subject} stops by itself, it stays stopped.` }}</p>
  </section>
</template>

<style scoped>
.roc { display: flex; flex-direction: column; gap: 2px; }
.roc-row { display: flex; gap: var(--space-2); align-items: center; font-size: var(--text-sm); }
.roc-dim { margin: 0; color: var(--faint); font-size: var(--text-xs); }
</style>
