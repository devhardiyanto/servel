<script setup lang="ts">
// Pratinjau edit lintas file (MVP 3, rename): tiap file dengan baris lama
// dan baru, centang file yang ikut diubah, lalu Apply.
import { computed, onMounted, ref } from 'vue'
import { trimCommon } from './edits'
import { baseName, dirName } from './paths'

export interface PreviewFile { path: string; rel: string; count: number; lines: { line: number; before: string; after: string }[] }
const props = defineProps<{ title: string; note?: string; files: PreviewFile[] }>()
const emit = defineEmits<{ apply: [paths: string[]]; cancel: [] }>()
const off = ref(new Set<string>())
const open = ref(new Set<string>(props.files.length <= 8 ? props.files.map((f) => f.path) : []))
const chosen = computed(() => props.files.filter((f) => !off.value.has(f.path)))
const total = computed(() => chosen.value.reduce((n, f) => n + f.count, 0))
const applyBtn = ref<HTMLButtonElement | null>(null)

const view = (l: { before: string; after: string }) => trimCommon(l.before, l.after)
function setOn(path: string, on: boolean): void {
  const s = new Set(off.value)
  if (on) s.delete(path)
  else s.add(path)
  off.value = s
}
function toggleOpen(path: string): void {
  const s = new Set(open.value)
  if (s.has(path)) s.delete(path)
  else s.add(path)
  open.value = s
}
onMounted(() => applyBtn.value?.focus())
</script>

<template>
  <div class="ke-scrim">
    <div class="ep ke-modal" role="dialog" aria-modal="true" aria-labelledby="ep-t" @keydown.esc="emit('cancel')">
      <h2 id="ep-t">{{ title }}</h2>
      <p>{{ total }} change{{ total === 1 ? '' : 's' }} in {{ chosen.length }} of {{ files.length }} file{{ files.length === 1 ? '' : 's' }}. Open files change in the editor and stay unsaved; other files are written now.</p>
      <p v-if="note" class="ep-note">{{ note }}</p>
      <div class="ep-list">
        <div v-for="f in files" :key="f.path" class="ep-f">
          <div class="ep-fh">
            <input type="checkbox" class="ep-cb" :checked="!off.has(f.path)" :aria-label="`Change ${f.rel}`" @change="setOn(f.path, ($event.target as HTMLInputElement).checked)" />
            <button type="button" class="ep-fb" :aria-expanded="open.has(f.path)" :title="f.path" @click="toggleOpen(f.path)">
              <span class="ep-caret" aria-hidden="true">{{ open.has(f.path) ? '▾' : '▸' }}</span><span class="ep-name">{{ baseName(f.rel) }}</span><span class="ep-dir">{{ f.rel === baseName(f.rel) ? '' : dirName(f.rel) }}</span><span class="ep-n">{{ f.count }}</span>
            </button>
          </div>
          <div v-if="open.has(f.path)" class="ep-lines">
            <div v-for="l in f.lines" :key="l.line" class="ep-l">
              <span class="ep-ln">{{ l.line + 1 }}</span>
              <span class="ep-code">
                <del :title="l.before.trim()"><span class="sg" aria-hidden="true">-</span>{{ view(l).before }}</del>
                <ins :title="l.after.trim()"><span class="sg" aria-hidden="true">+</span>{{ view(l).after }}</ins>
              </span>
            </div>
          </div>
        </div>
      </div>
      <div class="acts">
        <button type="button" class="ke-btn" @click="emit('cancel')">Cancel</button>
        <button ref="applyBtn" type="button" class="ke-btn pri" :disabled="!chosen.length" @click="emit('apply', chosen.map((f) => f.path))">Apply</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ke-modal.ep { width: min(720px, calc(100% - 32px)); margin-top: 10vh; }
.ep-note { margin-top: 6px !important; color: var(--amber) !important; }
.ep-list { margin-top: 12px; max-height: 50vh; overflow: auto; border: 1px solid var(--border); border-radius: 6px; background: var(--bg); }
.ep-fh { display: flex; align-items: center; gap: 4px; padding: 0 8px; }
.ep-cb { accent-color: var(--accent); }
.ep-fb { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; height: 26px; border: 0; background: none; color: var(--text); font: 13px var(--font-sans); text-align: left; cursor: pointer; }
.ep-fb:focus-visible, .ep-cb:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ep-caret { width: 10px; color: var(--muted); font-size: 10px; }
.ep-name { flex: none; max-width: 60%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ep-dir { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted); font-size: 12px; }
.ep-n { flex: none; margin-left: auto; min-width: 18px; padding: 0 5px; border-radius: 8px; background: var(--surface3); font-size: 11px; text-align: center; }
.ep-lines { padding: 0 8px 6px 36px; }
.ep-l { display: flex; gap: 10px; font: 12px/1.6 var(--font-mono); }
.ep-ln { flex: none; min-width: 28px; color: var(--faint); text-align: right; }
.ep-l + .ep-l { margin-top: 4px; }
.ep-code { flex: 1; min-width: 0; }
.ep-code del, .ep-code ins { display: block; padding: 0 6px; overflow: hidden; text-overflow: ellipsis; white-space: pre; text-decoration: none; }
.sg { display: inline-block; width: 14px; color: var(--muted); }
.ep-code del { background: color-mix(in srgb, var(--red) 20%, transparent); color: var(--text); }
.ep-code ins { background: color-mix(in srgb, var(--green) 20%, transparent); color: var(--text); }
</style>
