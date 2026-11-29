<script setup lang="ts">
// Satu simpul pohon nilai dump (rekursif). Simpul dengan anak bisa dibuka dan
// ditutup dengan tombol; dua tingkat pertama terbuka saat tampil.
import { computed, ref } from 'vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import { isOpenable, keyLabel, nodeHead, nodeNote, type DumpNode } from '@/utils/dumps'

defineOptions({ name: 'DumpTree' })
const props = withDefaults(defineProps<{ node: DumpNode; depth?: number }>(), { depth: 0 })

const open = ref(props.depth < 2)
const openable = computed(() => isOpenable(props.node))
const key = computed(() => keyLabel(props.node))
const head = computed(() => nodeHead(props.node))
const note = computed(() => nodeNote(props.node))
const valueClass = computed(() => `dt-${props.node.t}`)
</script>

<template>
  <li class="dt" role="treeitem" :aria-expanded="openable ? open : undefined">
    <div class="dt-row">
      <button
        v-if="openable"
        type="button"
        class="dt-toggle"
        :aria-label="`${open ? 'Collapse' : 'Expand'} ${node.k ?? head}`"
        @click="open = !open"
      >
        <UiIcon name="chevron" class="dt-chev" :class="{ 'dt-chev--open': open }" />
      </button>
      <span v-else class="dt-gap"></span>
      <span v-if="key" class="dt-key" :class="`dt-key--${node.kt}`">{{ key }}</span>
      <span class="dt-val" :class="valueClass">{{ head }}</span>
      <span v-if="node.ref" class="dt-note">&amp;{{ node.ref }}</span>
      <span v-if="note" class="dt-note">{{ note }}</span>
    </div>
    <ul v-if="openable && open && node.ch?.length" class="dt-children" role="group">
      <DumpTree v-for="(c, i) in node.ch" :key="i" :node="c" :depth="depth + 1" />
    </ul>
  </li>
</template>

<style scoped>
.dt { list-style: none; margin: 0; padding: 0; min-width: 0; }
.dt-row { display: flex; align-items: baseline; gap: 6px; min-width: 0; line-height: 1.6; }
.dt-toggle {
  flex: none;
  align-self: center;
  width: 16px;
  height: 16px;
  padding: 0;
  border: 0;
  border-radius: var(--radius-xs);
  background: none;
  color: var(--muted);
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.dt-toggle:hover { color: var(--text); background: var(--surface2); }
.dt-toggle:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
.dt-gap { flex: none; width: 16px; }
.dt-chev { transition: transform var(--dur-fast) var(--ease); }
.dt-chev--open { transform: rotate(90deg); }
.dt-key { flex: none; color: var(--muted); }
.dt-key--protected, .dt-key--private { color: var(--faint); }
.dt-val { min-width: 0; overflow-wrap: anywhere; white-space: pre-wrap; color: var(--text); }
.dt-string { color: var(--green); }
.dt-int, .dt-float { color: var(--accent); }
.dt-null, .dt-bool { color: var(--amber); }
.dt-label { color: var(--muted); }
.dt-note { flex: none; color: var(--faint); font-family: var(--font-sans); }
.dt-children { margin: 0; padding: 0 0 0 18px; border-left: 1px solid var(--border); margin-left: 7px; }
</style>
