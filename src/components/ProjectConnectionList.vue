<script setup lang="ts">
// Semua koneksi project terlihat tanpa membuka menu (N-F1, N-F9). Bisa dilipat
// menjadi satu baris supaya grid lebih tinggi; pilihannya diingat.
import { computed, ref } from 'vue'
import UiChip from '@/components/ui/UiChip.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import type { Connection } from '@/database/api'
import { kindLabel } from '@/database/connections'

const props = defineProps<{ links: Connection[]; activeId: string | null | undefined; disabled: boolean }>()
const emit = defineEmits<{ select: [id: string] }>()

const KEY = 'kova.project.connections.folded'
function stored(): boolean {
  try { return localStorage.getItem(KEY) === '1' } catch { return false }
}
const folded = ref(stored())
function fold(): void {
  folded.value = !folded.value
  try { localStorage.setItem(KEY, folded.value ? '1' : '0') } catch { /* tanpa penyimpanan: hanya sampai tab ditutup */ }
}
const active = computed(() => props.links.find((c) => c.id === props.activeId))
const about = (c: Connection): string => `${kindLabel(c.kind)} · ${c.source === 'saved' ? 'Manual' : 'Environment'}`
</script>

<template>
  <div class="pcl">
    <div class="pcl-head">
      <button type="button" class="pcl-fold" :aria-expanded="!folded" aria-controls="pcl-list" @click="fold">
        <UiIcon name="chevron" class="pcl-ch" :class="{ open: !folded }" />Connections ({{ links.length }})
      </button>
      <template v-if="folded && active">
        <span class="pcl-name">{{ active.name }}</span>
        <span class="pcl-about">{{ about(active) }}</span>
        <UiChip v-if="active.production" tone="warn">Production</UiChip>
      </template>
      <slot />
    </div>
    <ul v-show="!folded" id="pcl-list" class="pcl-list" aria-label="Project connections">
      <li v-for="c in links" :key="c.id">
        <button type="button" class="pcl-row" :aria-current="c.id === activeId ? 'true' : undefined" :title="c.name" :disabled="disabled" @click="c.id !== activeId && emit('select', c.id)">{{ c.name }}</button>
        <span class="pcl-about">{{ about(c) }}</span>
        <UiChip v-if="c.production" tone="warn">Production</UiChip>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.pcl { container-type: inline-size; display: flex; flex-direction: column; gap: 4px; min-width: 0; }
.pcl-head { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); min-width: 0; min-height: 28px; }
/* Panel sempit: menu tetap di baris judul, tanda dan Allow writes di bawahnya. */
@container (max-width: 460px) {
  .pcl-name, .pcl-about, .pcl-head :deep(.ui-chip), .pcl-head :deep(.ui-btn) { order: 2; }
  .pcl-name { padding-left: 20px; }
  .pcl-head :deep(.ui-menu-btn) { order: 1; }
  /* Mengisi sisa baris judul, supaya yang lain turun. */
  .pcl-head :deep(.pdb-sp) { flex: 1 1 calc(100% - 190px); }
  .pcl-head :deep(.ui-btn) { margin-left: auto; }
}
.pcl-fold { display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 6px 0 0; border: 0; border-radius: var(--radius-xs); background: none; color: var(--text); font: 600 13px var(--font-sans); cursor: pointer; }
.pcl-ch { color: var(--muted); }
.pcl-ch.open { transform: rotate(90deg); }
.pcl-list { list-style: none; margin: 0; padding: 0; max-height: 156px; overflow-y: auto; }
.pcl-list li { display: flex; align-items: center; gap: var(--space-2); min-height: 26px; padding-left: 20px; }
.pcl-row { min-width: 0; padding: 1px 0; border: 0; border-bottom: 1px solid transparent; background: none; color: var(--text); font: 13px var(--font-sans); text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; cursor: pointer; }
.pcl-row:hover:not(:disabled) { color: var(--accent); }
.pcl-row[aria-current] { color: var(--accent); border-bottom-color: var(--accent); cursor: default; }
.pcl-row:disabled { cursor: default; }
.pcl-fold:focus-visible, .pcl-row:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; border-radius: var(--radius-xs); }
.pcl-name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.pcl-about { flex: none; color: var(--faint); font: var(--text-xs) var(--font-mono); }
</style>
