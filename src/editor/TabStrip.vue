<script setup lang="ts">
// Baris tab satu grup editor.
import UiIcon from '@/components/ui/UiIcon.vue'
import FileIcon from './FileIcon.vue'
import type { Group, Tab } from './editorTypes'

defineProps<{ group: Group; index: number; many: boolean; hintOf: (tab: Tab) => string }>()
const emit = defineEmits<{ activate: [i: number]; close: [i: number]; menu: [event: MouseEvent, i: number]; key: [event: KeyboardEvent, i: number] }>()
</script>

<template>
  <div class="ke-tabs" role="tablist" :aria-label="`Open files${many ? ` in group ${index + 1}` : ''}`">
    <div
      v-for="(t, i) in group.tabs" :key="t.path" class="ke-tab" :class="{ on: i === group.active, pv: t.preview }" role="tab"
      :aria-selected="i === group.active" :title="t.rel" :tabindex="i === Math.max(0, group.active) ? 0 : -1" :data-tab="`${group.key}-${i}`"
      :aria-label="`${t.name}${hintOf(t) ? `, ${hintOf(t)}` : ''}${t.dirty ? ', unsaved' : ''}${t.preview ? ', preview' : ''}`"
      @click="emit('activate', i)" @dblclick="t.preview = false" @keydown="emit('key', $event, i)"
      @auxclick.prevent="emit('close', i)" @contextmenu.prevent="emit('menu', $event, i)"
    >
      <FileIcon :name="t.name" />
      <span class="nm" :class="{ del: t.banner?.kind === 'deleted' }">{{ t.name }}</span>
      <span v-if="hintOf(t) || t.banner?.kind === 'deleted'" class="hint">{{ [hintOf(t), t.banner?.kind === 'deleted' ? 'deleted' : ''].filter(Boolean).join(' · ') }}</span>
      <span v-if="t.dirty" class="dot" aria-label="unsaved">●</span>
      <button v-else type="button" class="x" :aria-label="`Close ${t.name}`" tabindex="-1" @click.stop="emit('close', i)"><UiIcon name="close" /></button>
    </div>
  </div>
</template>

<style scoped>
.ke-tabs { height: 34px; flex: none; display: flex; overflow: auto hidden; background: var(--surface); border-bottom: 1px solid var(--border); }
.ke-tab { display: flex; align-items: center; gap: 7px; padding: 0 8px 0 12px; flex: none; white-space: nowrap; color: var(--muted); border-right: 1px solid var(--border); cursor: pointer; }
.ke-tab.on { background: var(--bg); color: var(--text); box-shadow: inset 0 2px 0 var(--accent); }
.ke-tab:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ke-tab.pv .nm { font-style: italic; }
.ke-tab .nm.del { text-decoration: line-through; color: var(--red); }
.ke-tab .hint { color: var(--faint); font-size: 11px; }
.ke-tab .dot { color: var(--amber); font-size: 10px; width: 18px; text-align: center; }
.ke-tab .x { width: 18px; height: 18px; padding: 2px; display: inline-flex; border: 0; border-radius: 4px; background: none; color: var(--faint); cursor: pointer; }
.ke-tab .x:hover, .ke-tab .x:focus-visible { background: var(--surface3); color: var(--text); }
</style>
