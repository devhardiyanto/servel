<script lang="ts">
import type { SearchHit } from './api'

export interface FileRes { path: string; rel: string; hits: SearchHit[]; open: boolean; off: Set<number>; skip: boolean }
</script>

<script setup lang="ts">
// Daftar hasil Search per file, dengan centang saat Replace dipakai.
import { ref } from 'vue'
import { baseName } from './paths'

defineProps<{ results: FileRes[]; replacing: boolean }>()
const emit = defineEmits<{
  open: [file: FileRes, hit: SearchHit]
  file: [file: FileRes, on: boolean]
  hit: [file: FileRes, i: number, on: boolean]
  toggle: [file: FileRes]
  dismiss: [file: FileRes]
}>()
const listEl = ref<HTMLElement | null>(null)
/** Baris yang ditampilkan per file: sisanya ditulis sebagai angka. */
const HITS_SHOWN = 200

/** Potongan pratinjau: teks biasa dan bagian yang cocok. */
function segments(h: SearchHit): { t: string; m?: number }[] {
  const out: { t: string; m?: number }[] = []
  let at = 0
  h.ranges.forEach(([s, e], i) => {
    const a = s - h.offset
    const b = e - h.offset
    if (a < at || a >= h.preview.length) return
    out.push({ t: h.preview.slice(at, a) })
    out.push({ t: h.preview.slice(a, Math.min(b, h.preview.length)), m: i })
    at = Math.min(b, h.preview.length)
  })
  out.push({ t: h.preview.slice(at) })
  return out
}

// Panah atas/bawah di daftar hasil.
function listKey(e: KeyboardEvent): void {
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
  const items = Array.from(listEl.value?.querySelectorAll<HTMLElement>('[data-nav]') ?? [])
  const i = items.indexOf(document.activeElement as HTMLElement)
  const next = items[Math.max(0, Math.min(items.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))]
  if (next) { e.preventDefault(); next.focus() }
}
</script>

<template>
  <div ref="listEl" class="ks-list" role="tree" aria-label="Search results" @keydown="listKey">
    <div v-for="f in results" :key="f.path" class="ks-file" role="treeitem" :aria-expanded="f.open">
      <div class="ks-fh">
        <input v-if="replacing" type="checkbox" class="ks-cb" :checked="!f.skip" :aria-label="`Replace in ${f.rel}`" @change="emit('file', f, ($event.target as HTMLInputElement).checked)" />
        <button type="button" class="ks-fb" data-nav :title="f.path" @click="emit('toggle', f)">
          <span class="ks-caret" aria-hidden="true">{{ f.open ? '▾' : '▸' }}</span>
          <span class="ks-fn">{{ baseName(f.path) }}</span>
          <span class="ks-fd">{{ f.rel.includes('/') ? f.rel.slice(0, f.rel.lastIndexOf('/')) : '' }}</span>
          <span class="ks-n">{{ f.hits.reduce((n, h) => n + h.ranges.length, 0) }}</span>
        </button>
        <button type="button" class="ks-x" :aria-label="`Dismiss ${f.rel}`" title="Dismiss" @click="emit('dismiss', f)">×</button>
      </div>
      <div v-if="f.open" role="group">
        <div v-for="(h, i) in f.hits.slice(0, HITS_SHOWN)" :key="h.line" class="ks-hit">
          <input v-if="replacing" type="checkbox" class="ks-cb" :checked="!f.skip && !f.off.has(i)" :aria-label="`Replace on line ${h.line + 1}`" @change="emit('hit', f, i, ($event.target as HTMLInputElement).checked)" />
          <button type="button" class="ks-hb" data-nav :title="`Line ${h.line + 1}`" @click="emit('open', f, h)">
            <span class="ks-ln">{{ h.line + 1 }}</span>
            <span class="ks-pv"><template v-for="(s, k) in segments(h)" :key="k"><template v-if="s.m === undefined">{{ s.t }}</template><template v-else-if="replacing && h.replaced"><del>{{ s.t }}</del><ins>{{ h.replaced[s.m] }}</ins></template><mark v-else>{{ s.t }}</mark></template></span>
          </button>
        </div>
        <p v-if="f.hits.length > HITS_SHOWN" class="ks-more">{{ f.hits.length - HITS_SHOWN }} more lines in this file</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ks-fb:focus-visible, .ks-hb:focus-visible, .ks-x:focus-visible, .ks-cb:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ks-list { flex: 1; min-height: 0; overflow: auto; padding-bottom: 12px; }
.ks-fh, .ks-hit { display: flex; align-items: center; padding-left: 6px; }
.ks-fh:hover, .ks-hit:hover { background: var(--surface2); }
.ks-cb { flex: none; margin: 0 4px 0 0; accent-color: var(--accent); }
.ks-fb, .ks-hb { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; height: 22px; border: 0; background: none; color: var(--text); font: 13px var(--font-sans); text-align: left; cursor: pointer; white-space: nowrap; padding: 0 4px; }
.ks-caret { width: 10px; flex: none; color: var(--muted); font-size: 10px; }
.ks-fn { flex: none; }
.ks-fd { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; color: var(--muted); font-size: 12px; }
.ks-n { flex: none; min-width: 18px; padding: 0 5px; border-radius: 8px; background: var(--surface3); color: var(--text); font-size: 11px; text-align: center; }
.ks-x { flex: none; width: 20px; height: 20px; border: 0; border-radius: 3px; background: none; color: var(--faint); cursor: pointer; visibility: hidden; }
.ks-fh:hover .ks-x, .ks-x:focus-visible { visibility: visible; }
.ks-hb { padding-left: 18px; }
.ks-ln { flex: none; min-width: 24px; color: var(--faint); font-size: 11px; text-align: right; }
.ks-pv { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; font-size: 12px; }
.ks-pv mark { background: color-mix(in srgb, var(--amber) 30%, transparent); color: var(--text); border-radius: 2px; }
.ks-pv del { background: color-mix(in srgb, var(--red) 25%, transparent); color: var(--text); }
.ks-pv ins { background: color-mix(in srgb, var(--green) 25%, transparent); color: var(--text); text-decoration: none; }
.ks-more { margin: 2px 0 4px 44px; color: var(--muted); font-size: 12px; }
</style>
