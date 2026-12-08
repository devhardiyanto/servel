<script setup lang="ts">
// View Outline (KE1 K1): simbol file aktif dari LSP `textDocument/documentSymbol`
// (pohon yang sama dengan breadcrumbs dan Quick Open `@`). Mengikuti kursor:
// simbol terdalam di posisi kursor disorot. Keadaan kosong, memuat, dan
// tanpa language server menyebut penyebab dan langkah berikutnya (K8).
import { computed, nextTick, reactive, ref } from 'vue'
import { chainAt, kindName, type Pos, type Sym } from './symbols'

export interface OutlineServer { state: string; label: string; install?: string }

const props = defineProps<{
  /** Nama file aktif, null bila tidak ada tab. */
  file: string | null
  lang: string
  /** null: tidak ada language server untuk jenis file ini. */
  server: OutlineServer | null
  /** undefined: belum dimuat; null: server tidak memberi simbol. */
  tree: Sym[] | null | undefined
  pos: Pos | null
}>()
const emit = defineEmits<{ go: [sym: Sym]; restart: []; copyInstall: [] }>()

interface Row { s: Sym; depth: number; id: string; kids: boolean }
const collapsed = reactive(new Set<string>())
const focusId = ref<string | null>(null)
const treeEl = ref<HTMLElement | null>(null)

const idOf = (s: Sym) => `${s.sel.start.line}:${s.sel.start.character}:${s.name}`
const rows = computed<Row[]>(() => {
  const out: Row[] = []
  const walk = (list: Sym[], depth: number) => {
    for (const s of list) {
      const id = idOf(s)
      out.push({ s, depth, id, kids: s.children.length > 0 })
      if (s.children.length && !collapsed.has(id)) walk(s.children, depth + 1)
    }
  }
  walk(props.tree ?? [], 0)
  return out
})
/** Simbol terdalam di posisi kursor. */
const activeId = computed(() => {
  if (!props.tree || !props.pos) return null
  const chain = chainAt(props.tree, props.pos)
  return chain.length ? idOf(chain[chain.length - 1]) : null
})
const focusIndex = computed(() => {
  const want = focusId.value ?? activeId.value
  return Math.max(0, rows.value.findIndex((r) => r.id === want))
})

/** Huruf jenis simbol dan kelas warnanya. */
function glyph(kind: number): { t: string; c: string } {
  switch (kind) {
    case 5: return { t: 'C', c: 'ty' }
    case 11: return { t: 'I', c: 'ty' }
    case 10: return { t: 'E', c: 'ty' }
    case 23: return { t: 'S', c: 'ty' }
    case 26: return { t: 'T', c: 'ty' }
    case 6: case 9: case 12: return { t: 'ƒ', c: 'fn' }
    case 7: case 8: case 20: return { t: 'p', c: 'pr' }
    case 13: return { t: 'v', c: 'pr' }
    case 14: case 22: return { t: 'k', c: 'pr' }
    case 2: case 3: case 4: return { t: '{}', c: 'ns' }
    default: return { t: '·', c: 'ns' }
  }
}

const empty = computed<{ text: string; action?: 'restart' | 'copy' } | null>(() => {
  if (!props.file) return { text: 'Open a file to see its outline.' }
  const s = props.server
  if (!s) return { text: `No outline for ${props.lang}. The outline comes from a language server, and Kova has none for this file type.` }
  if (s.state === 'missing') return { text: `The outline needs ${s.install ?? 'a language server'} for ${props.lang}, and it is not installed.`, action: 'copy' }
  if (s.state === 'stopped' || s.state === 'error') return { text: `${s.label} stopped, so there is no outline.`, action: 'restart' }
  if (s.state === 'starting' || s.state === 'restarting' || props.tree === undefined) return { text: `Loading symbols for ${props.file}…` }
  if (props.tree === null) return { text: `${s.label} gave no outline for ${props.file}.`, action: 'restart' }
  if (!props.tree.length) return { text: `${props.file} has no symbols.` }
  return null
})

function toggle(r: Row): void {
  if (!r.kids) return
  if (collapsed.has(r.id)) collapsed.delete(r.id)
  else collapsed.add(r.id)
}
function collapseAll(): void {
  for (const r of rows.value) if (r.kids) collapsed.add(r.id)
}
function go(r: Row): void {
  focusId.value = r.id
  emit('go', r.s)
}
function focusRow(): void {
  void nextTick(() => treeEl.value?.querySelector<HTMLElement>(`[data-row="${focusIndex.value}"]`)?.focus())
}
function key(e: KeyboardEvent): void {
  const list = rows.value
  if (!list.length) return
  const i = focusIndex.value
  const cur = list[i]
  let handled = true
  if (e.key === 'ArrowDown') focusId.value = list[Math.min(list.length - 1, i + 1)].id
  else if (e.key === 'ArrowUp') focusId.value = list[Math.max(0, i - 1)].id
  else if (e.key === 'Home') focusId.value = list[0].id
  else if (e.key === 'End') focusId.value = list[list.length - 1].id
  else if (e.key === 'ArrowRight' && cur.kids) {
    if (collapsed.has(cur.id)) collapsed.delete(cur.id)
    else focusId.value = list[i + 1]?.id ?? cur.id
  } else if (e.key === 'ArrowLeft') {
    if (cur.kids && !collapsed.has(cur.id)) collapsed.add(cur.id)
    else {
      const parent = list.slice(0, i).reverse().find((r) => r.depth < cur.depth)
      if (parent) focusId.value = parent.id
    }
  } else if (e.key === 'Enter' || e.key === ' ') emit('go', cur.s)
  else handled = false
  if (handled) {
    e.preventDefault()
    focusRow()
  }
}

defineExpose({ focus: focusRow })
</script>

<template>
  <aside class="ko" aria-label="Outline">
    <div class="ko-sh">
      <span>Outline</span>
      <span v-if="file && tree?.length" class="ko-sub">follows cursor</span>
      <span class="ko-sp"></span>
      <button v-if="tree?.length" type="button" class="ko-icon" aria-label="Collapse all" title="Collapse all" @click="collapseAll">
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><path d="M3 3h10v10H3z M5.5 8h5"/></svg>
      </button>
    </div>
    <div v-if="empty" class="ko-empty" role="status">
      <p>{{ empty.text }}</p>
      <button v-if="empty.action === 'restart'" type="button" class="ke-btn" @click="emit('restart')">Restart language server</button>
      <button v-else-if="empty.action === 'copy'" type="button" class="ke-btn" @click="emit('copyInstall')">Copy install command</button>
    </div>
    <div v-else ref="treeEl" class="ko-tree" role="tree" :aria-label="`Symbols in ${file}`" @keydown="key">
      <div
        v-for="(r, i) in rows" :key="r.id" :data-row="i" role="treeitem" class="ko-row" :class="{ on: r.id === activeId }"
        :style="{ paddingLeft: `${8 + r.depth * 14}px` }" :tabindex="i === focusIndex ? 0 : -1" :aria-level="r.depth + 1"
        :aria-expanded="r.kids ? !collapsed.has(r.id) : undefined" :aria-current="r.id === activeId ? 'location' : undefined"
        :aria-label="`${kindName(r.s.kind)} ${r.s.name}`" :title="`${kindName(r.s.kind)} ${r.s.name}${r.s.detail ? ' · ' + r.s.detail : ''}`"
        @click="go(r)" @focus="focusId = r.id"
      >
        <span class="ko-caret" aria-hidden="true" @click.stop="toggle(r)">{{ r.kids ? (collapsed.has(r.id) ? '▸' : '▾') : '' }}</span>
        <span class="ko-g" :class="glyph(r.s.kind).c" aria-hidden="true">{{ glyph(r.s.kind).t }}</span>
        <span class="ko-name">{{ r.s.name }}</span>
        <span v-if="r.s.detail" class="ko-det">{{ r.s.detail }}</span>
      </div>
    </div>
  </aside>
</template>

<style scoped>
.ko { display: flex; flex-direction: column; min-height: 0; min-width: 0; height: 100%; }
.ko-sh { height: 34px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 6px 0 14px; font-size: 12px; font-weight: 600; color: var(--muted); }
.ko-sub { font-weight: 400; color: var(--faint); }
.ko-sp { flex: 1; }
.ko-icon { width: 24px; height: 22px; display: inline-flex; align-items: center; justify-content: center; border: 0; border-radius: 4px; background: none; color: var(--muted); cursor: pointer; }
.ko-icon:hover { background: var(--surface2); color: var(--text); }
.ko-icon:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ko-tree { flex: 1; min-height: 0; overflow: auto; padding-bottom: 12px; }
.ko-row { display: flex; align-items: center; gap: 6px; height: 22px; padding-right: 8px; cursor: pointer; white-space: nowrap; user-select: none; }
.ko-row:hover { background: var(--surface2); }
.ko-row.on { background: rgba(111, 195, 234, .12); box-shadow: inset 0 0 0 1px rgba(111, 195, 234, .35); }
.ko-row:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ko-caret { width: 12px; flex: none; color: var(--muted); font-size: 10px; }
.ko-g { width: 14px; flex: none; text-align: center; font: 600 11px var(--font-mono); }
.ko-g.ty { color: #8ad0f0; }
.ko-g.fn { color: #e8c98a; }
.ko-g.pr { color: #f0b9a2; }
.ko-g.ns { color: var(--muted); }
.ko-name { overflow: hidden; text-overflow: ellipsis; }
.ko-det { color: var(--faint); font-size: 12px; overflow: hidden; text-overflow: ellipsis; }
.ko-empty { padding: 8px 14px; color: var(--muted); font-size: 12px; }
.ko-empty p { margin: 0 0 10px; line-height: 1.5; }
</style>
