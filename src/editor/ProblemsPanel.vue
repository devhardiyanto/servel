<script setup lang="ts">
// Panel Problems (MVP 3): diagnostics dari semua language server, per file.
// Klik baris membuka file di posisi masalahnya.
import { computed, ref } from 'vue'
import { problems, type LspDiag } from './lsp'
import { baseName, relPath } from './paths'

const props = defineProps<{ root: string }>()
const emit = defineEmits<{ open: [path: string, line: number, col: number] }>()
const filter = ref('')
const collapsed = ref(new Set<string>())

const SEV = ['', 'error', 'warning', 'info', 'hint']
const files = computed(() => {
  const q = filter.value.trim().toLowerCase()
  const list = [...problems.values()]
    .map((f) => ({
      ...f,
      rel: relPath(f.path, props.root),
      diags: [...f.diags]
        .filter((d) => !q || d.message.toLowerCase().includes(q) || f.path.toLowerCase().includes(q))
        .sort((a, b) => (a.severity ?? 1) - (b.severity ?? 1) || a.range.start.line - b.range.start.line),
    }))
    .filter((f) => f.diags.length)
  return list.sort((a, b) => a.rel.localeCompare(b.rel))
})
const counts = computed(() => {
  let e = 0
  let w = 0
  for (const f of problems.values()) for (const d of f.diags) { if ((d.severity ?? 1) === 1) e++; else if (d.severity === 2) w++ }
  return { e, w }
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
defineExpose({ counts })
</script>

<template>
  <div class="kp">
    <div class="kp-bar">
      <input v-model="filter" class="kp-filter" spellcheck="false" placeholder="Filter, e.g. text or file name" aria-label="Filter problems" />
      <span class="kp-count">{{ counts.e }} error{{ counts.e === 1 ? '' : 's' }}, {{ counts.w }} warning{{ counts.w === 1 ? '' : 's' }}</span>
    </div>
    <div class="kp-list" role="tree" aria-label="Problems" @keydown="key">
      <p v-if="!problems.size" class="kp-empty">No problems found in open files. Problems come from the language server for each file type.</p>
      <p v-else-if="!files.length" class="kp-empty">No problems match "{{ filter }}".</p>
      <div v-for="f in files" :key="f.uri" role="treeitem" :aria-expanded="!collapsed.has(f.uri)">
        <button type="button" class="kp-file" data-nav :title="f.path" @click="toggle(f.uri)">
          <span class="kp-caret" aria-hidden="true">{{ collapsed.has(f.uri) ? '▸' : '▾' }}</span>
          <span>{{ baseName(f.path) }}</span>
          <span class="kp-dir">{{ f.rel.includes('/') ? f.rel.slice(0, f.rel.lastIndexOf('/')) : '' }}</span>
          <span class="kp-n">{{ f.diags.length }}</span>
        </button>
        <div v-if="!collapsed.has(f.uri)" role="group">
          <button v-for="(d, i) in f.diags" :key="i" type="button" class="kp-d" data-nav @click="open(f.path, d)">
            <span class="kp-sev" :class="SEV[d.severity ?? 1]" :aria-label="SEV[d.severity ?? 1]" role="img"></span>
            <span class="kp-msg">{{ d.message }}</span>
            <span class="kp-src">{{ d.source ?? '' }}<template v-if="d.code !== undefined && d.code !== ''">({{ d.code }})</template></span>
            <span class="kp-pos">[Ln {{ d.range.start.line + 1 }}, Col {{ d.range.start.character + 1 }}]</span>
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.kp { height: 100%; display: flex; flex-direction: column; min-height: 0; }
.kp-bar { flex: none; display: flex; align-items: center; gap: 12px; padding: 6px 12px; }
.kp-filter { width: 260px; height: 24px; box-sizing: border-box; padding: 0 8px; border: 1px solid var(--border-strong); border-radius: 4px; background: var(--bg); color: var(--text); font: 12px var(--font-sans); outline: none; }
.kp-filter:focus { border-color: var(--accent); }
.kp-count { color: var(--muted); font-size: 12px; }
.kp-list { flex: 1; min-height: 0; overflow: auto; padding-bottom: 8px; }
.kp-empty { margin: 8px 14px; color: var(--muted); }
.kp-file, .kp-d { display: flex; align-items: center; gap: 8px; width: 100%; height: 22px; padding: 0 12px; border: 0; background: none; color: var(--text); font: 13px var(--font-sans); text-align: left; cursor: pointer; white-space: nowrap; }
.kp-file:hover, .kp-d:hover { background: var(--surface2); }
.kp-file:focus-visible, .kp-d:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.kp-caret { width: 10px; color: var(--muted); font-size: 10px; }
.kp-dir { color: var(--muted); font-size: 12px; }
.kp-n { min-width: 18px; padding: 0 5px; border-radius: 8px; background: var(--surface3); font-size: 11px; text-align: center; }
.kp-d { padding-left: 30px; }
.kp-sev { flex: none; width: 8px; height: 8px; border-radius: 50%; background: var(--red); }
.kp-sev.warning { background: var(--amber); border-radius: 1px; transform: rotate(45deg); }
.kp-sev.info, .kp-sev.hint { background: var(--accent); }
.kp-msg { overflow: hidden; text-overflow: ellipsis; }
.kp-src, .kp-pos { flex: none; color: var(--muted); font-size: 12px; }
</style>
