<script setup lang="ts">
// Panel Problems (MVP 3): diagnostics dari semua language server, per file.
// Klik baris membuka file di posisi masalahnya.
import { computed, ref } from 'vue'
import { problems, type LspDiag } from './lsp'
import UiIcon from '@/components/ui/UiIcon.vue'
import FileIcon from './FileIcon.vue'
import SevIcon from './SevIcon.vue'
import { baseName, placeOf } from './paths'

const props = defineProps<{ rel: (path: string) => string; multi: boolean }>()
const emit = defineEmits<{ open: [path: string, line: number, col: number] }>()
const filter = ref('')
const collapsed = ref(new Set<string>())

const SEV = ['error', 'error', 'warning', 'info', 'hint'] as const
const LABEL = { error: 'Error', warning: 'Warning', info: 'Info', hint: 'Hint' }
const files = computed(() => {
  const q = filter.value.trim().toLowerCase()
  const list = [...problems.values()]
    .map((f) => ({
      ...f,
      rel: props.rel(f.path),
      diags: [...f.diags]
        .filter((d) => !q || [d.message, d.source ?? '', SEV[d.severity ?? 1]].some((x) => x.toLowerCase().includes(q)) || f.path.toLowerCase().includes(q))
        .sort((a, b) => (a.severity ?? 1) - (b.severity ?? 1) || a.range.start.line - b.range.start.line),
    }))
    .filter((f) => f.diags.length)
  return list.sort((a, b) => a.rel.localeCompare(b.rel))
})
function toggle(path: string): void {
  const s = new Set(collapsed.value)
  if (s.has(path)) s.delete(path)
  else s.add(path)
  collapsed.value = s
}
function open(path: string, d: LspDiag): void {
  emit('open', path, d.range.start.line + 1, d.range.start.character + 1)
}
function key(e: KeyboardEvent): void {
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
  const items = Array.from((e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('[data-nav]'))
  const i = items.indexOf(document.activeElement as HTMLElement)
  const next = items[Math.max(0, Math.min(items.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))]
  if (next) { e.preventDefault(); next.focus() }
}
</script>

<template>
  <div class="kp">
    <Teleport defer to="#ke-ptools">
      <label class="kp-filter"><UiIcon name="search" /><input v-model="filter" spellcheck="false" placeholder="Filter, e.g. vue or error" aria-label="Filter problems" /></label>
    </Teleport>
    <div class="kp-list" role="tree" aria-label="Problems" @keydown="key">
      <p v-if="!problems.size" class="kp-empty"><SevIcon kind="ok" />No problems in open files.</p>
      <p v-else-if="!files.length" class="kp-empty">No problems match "{{ filter }}".</p>
      <div v-for="f in files" :key="f.uri" role="treeitem" :aria-expanded="!collapsed.has(f.uri)">
        <button type="button" class="kp-file" data-nav :title="f.path" @click="toggle(f.uri)">
          <UiIcon name="chevron" class="kp-caret" :class="{ open: !collapsed.has(f.uri) }" />
          <FileIcon :name="baseName(f.path)" />
          <span class="kp-name">{{ baseName(f.path) }}</span>
          <span class="kp-dir">{{ placeOf(f.rel, multi) }}</span>
          <span class="kp-n">{{ f.diags.length }}</span>
        </button>
        <div v-if="!collapsed.has(f.uri)" role="group">
          <button v-for="(d, i) in f.diags" :key="i" type="button" class="kp-d" data-nav @click="open(f.path, d)">
            <SevIcon :kind="SEV[d.severity ?? 1]" />
            <span class="kp-msg"><span class="kp-sr">{{ LABEL[SEV[d.severity ?? 1]] }}: </span>{{ d.message }}</span>
            <span class="kp-src">{{ [d.source, d.code].filter((x) => x !== undefined && x !== '').join(' ') }}</span>
            <span class="kp-pos" :aria-label="`Line ${d.range.start.line + 1}, column ${d.range.start.character + 1}`">{{ d.range.start.line + 1 }}:{{ d.range.start.character + 1 }}</span>
          </button>
        </div>
      </div>
      <p class="kp-empty">Problems come from files that are open, or that a language server checked on its own.</p>
    </div>
  </div>
</template>

<style scoped>
.kp { height: 100%; display: flex; flex-direction: column; min-height: 0; }
.kp-filter { flex: 0 1 220px; min-width: 0; height: 24px; box-sizing: border-box; display: flex; align-items: center; gap: 6px; margin-right: 4px; padding: 0 8px; border: 1px solid var(--border-strong); border-radius: 6px; background: var(--bg); color: var(--muted); }
.kp-filter input { flex: 1; min-width: 0; padding: 0; border: 0; background: none; color: var(--text); font: 12px var(--font-sans); outline: none; }
.kp-filter:focus-within { border-color: var(--accent); }
@container ke-prow (max-width: 440px) { .kp-filter .ui-icon { display: none; } }
.kp-list { flex: 1; min-height: 0; overflow: auto; padding: 4px 0 8px; }
.kp-empty { display: flex; align-items: center; gap: 6px; margin: 6px 14px; color: var(--muted); font-size: 12px; }
.kp-file, .kp-d { display: flex; align-items: center; gap: 8px; width: 100%; height: 24px; padding: 0 14px 0 8px; border: 0; background: none; color: var(--text); font: 13px var(--font-sans); text-align: left; cursor: pointer; white-space: nowrap; }
.kp-file:hover, .kp-d:hover { background: var(--surface2); }
.kp-file:focus-visible, .kp-d:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.kp-caret { color: var(--muted); }
.kp-caret.open { transform: rotate(90deg); }
.kp-name { flex: none; font-weight: 500; }
.kp-dir { min-width: 0; overflow: hidden; text-overflow: ellipsis; color: var(--faint); font-size: 12px; }
.kp-n { color: var(--muted); font-size: 12px; }
.kp-d { padding-left: 30px; font-size: 12px; }
.kp-msg { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
.kp-src { flex: none; color: var(--faint); }
.kp-pos { flex: none; margin-left: auto; color: var(--faint); font-family: var(--font-mono); }
.kp-sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
</style>
