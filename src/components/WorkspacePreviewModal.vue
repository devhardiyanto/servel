<script setup lang="ts">
// Pratinjau .code-workspace sebelum dibuka dari Projects (canvas W2): folder
// yang ada, yang tidak ditemukan, dan setting yang tidak diterapkan.
import UiModal from '@/components/ui/UiModal.vue'
import UiButton from '@/components/ui/UiButton.vue'
import { computed } from 'vue'
import { useEditorEntry } from '@/composables/useEditorEntry'

const entry = useEditorEntry()
const p = entry.preview
const usable = computed(() => p.value?.folders.filter((f) => f.exists && !f.unsupported) ?? [])
</script>

<template>
  <UiModal :open="!!p" :title="p ? `Open ${p.name}.code-workspace` : ''" size="sm" @close="p = null">
    <template v-if="p">
      <p class="wp-dim">Kova Editor opens these folders in one window. {{ p.source }} and the folders stay unchanged.</p>
      <ul class="wp-list">
        <li v-for="f in p.folders" :key="f.path" :class="{ 'wp-off': !f.exists || f.unsupported }">
          <b>{{ f.name }}</b>
          <span class="wp-path">{{ f.path }}</span>
          <span v-if="!f.exists" class="wp-why">Folder not found, skipped</span>
          <span v-else-if="f.unsupported" class="wp-why">{{ f.unsupported }}</span>
        </li>
      </ul>
      <p v-if="p.ignored.length" class="wp-dim">Not applied: {{ p.ignored.join(', ') }}. Kova reads the folder list only.</p>
    </template>
    <template #footer>
      <UiButton size="md" @click="p = null">Cancel</UiButton>
      <UiButton size="md" variant="accent" :disabled="!usable.length" @click="entry.confirmPreview()">
        Open {{ usable.length }} folder{{ usable.length === 1 ? '' : 's' }}
      </UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.wp-dim { margin: 0 0 var(--space-2); color: var(--muted); font-size: var(--text-xs); }
.wp-list { list-style: none; margin: 0 0 var(--space-2); padding: 0; display: flex; flex-direction: column; gap: 6px; font-size: var(--text-sm); }
.wp-list li { display: flex; flex-direction: column; gap: 1px; }
.wp-path { font-family: var(--font-mono); font-size: var(--text-xs); color: var(--muted); word-break: break-all; }
.wp-why { font-size: var(--text-xs); color: var(--amber); }
.wp-off b { color: var(--muted); }
</style>
