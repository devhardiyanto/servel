<script setup lang="ts">
// Search seluruh workspace (MVP 2): regex, huruf besar/kecil, kata utuh,
// include/exclude glob, dan Replace dengan pratinjau per baris (centang
// file atau baris yang ikut diganti). Pencariannya di useWorkspaceSearch.ts.
import { computed, nextTick, onBeforeUnmount, ref } from 'vue'
import type { SearchHit } from './api'
import type { LineEdit } from './edits'
import UiIcon from '@/components/ui/UiIcon.vue'
import SearchResults from './SearchResults.vue'
import { useWorkspaceSearch, type FileRes } from './useWorkspaceSearch'

const props = defineProps<{
  rootName: string
  roots: string[]
  /** Path tampilan relatif (dengan nama folder bila workspace). */
  rel: (path: string) => string
  apply: (files: { path: string; edits: LineEdit[] }[]) => Promise<{ files: number; replaced: number; skipped: number }>
}>()
const emit = defineEmits<{ open: [path: string, line: number, col: number, endCol: number]; toast: [text: string] }>()

const search = useWorkspaceSearch({ roots: () => props.roots, rel: (path) => props.rel(path) })
const {
  q, replaceOn, results, state, summary, error, ready, plan, canReplace, confirm, run, stop, setFile, setHit, showMore, toggleFile, closedRoots, toggleRoot, folded, expandAll, dismissFile, askReplace,
} = search
const showDetails = ref(false)
const input = ref<HTMLInputElement | null>(null)
const replaceInput = ref<HTMLInputElement | null>(null)

const replacing = computed(() => replaceOn.value && !!q.pattern)
const where = computed(() => (props.roots.length > 1 ? `${props.roots.length} folders` : props.rootName))

function toggle(key: 'regex' | 'caseSensitive' | 'wholeWord'): void {
  q[key] = !q[key]
}

function openHit(f: FileRes, h: SearchHit): void {
  const [s, e] = h.ranges[0]
  emit('open', f.path, h.line + 1, s + 1, e + 1)
}
async function doReplace(): Promise<void> {
  const list = confirm.value?.files
  confirm.value = null
  if (!list) return
  try {
    const r = await props.apply(list)
    emit('toast', `Replaced ${r.replaced} in ${r.files} file${r.files === 1 ? '' : 's'}.${r.skipped ? ` ${r.skipped} skipped because the text changed since the search.` : ''} Open files are changed but not saved.`)
  } catch (e) {
    emit('toast', `Replace stopped: ${String(e)}`)
  }
  run()
}

/** Fokus ke kotak cari, opsional dengan teks (pilihan di editor). */
function focus(text?: string, replace?: boolean): void {
  if (text && !text.includes('\n')) q.pattern = text
  if (replace) replaceOn.value = true
  void nextTick(() => { const el = replace && q.pattern ? replaceInput.value : input.value; el?.focus(); el?.select() })
}
function refresh(): void {
  if (q.pattern) run()
}
const vFocus = { mounted: (el: HTMLElement) => el.focus() }
/** Enter mencari sekarang; Alt C / Alt W / Alt R seperti VS Code. */
function formKey(e: KeyboardEvent): void {
  if (e.key === 'Enter' && e.target instanceof HTMLInputElement) { e.preventDefault(); run(); return }
  if (!e.altKey || e.ctrlKey) return
  const k = e.key.toLowerCase()
  const map: Record<string, 'caseSensitive' | 'wholeWord' | 'regex'> = { c: 'caseSensitive', w: 'wholeWord', r: 'regex' }
  if (map[k]) { e.preventDefault(); toggle(map[k]) }
}
defineExpose({ focus, refresh })
onBeforeUnmount(search.dispose)
</script>

<template>
  <section class="ks" aria-label="Search" @keydown.esc="stop">
    <div class="ks-sh">
      <span>Search</span>
      <span class="ks-sp"></span>
      <button type="button" class="ks-icon" :aria-pressed="showDetails" aria-label="Toggle include and exclude" title="Files to include and exclude" @click="showDetails = !showDetails">
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><path d="M3 4.5h10 M3 8h10 M3 11.5h10"/></svg>
      </button>
      <button type="button" class="ks-icon" aria-label="Refresh" title="Search again" :disabled="!q.pattern" @click="run">
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><path d="M13 8a5 5 0 1 1-1.5-3.5 M13 2.5V5h-2.5"/></svg>
      </button>
    </div>
    <div class="ks-form" @keydown="formKey">
        <div class="ks-field" :class="{ bad: state === 'error' }">
          <input ref="input" v-model="q.pattern" class="ks-in" spellcheck="false" placeholder="Search" aria-label="Search" :aria-invalid="state === 'error'" />
          <button type="button" class="ks-opt" :aria-pressed="q.caseSensitive" title="Match case (Alt C)" aria-label="Match case" @click="toggle('caseSensitive')">Aa</button>
          <button type="button" class="ks-opt" :aria-pressed="q.wholeWord" title="Match whole word (Alt W)" aria-label="Match whole word" @click="toggle('wholeWord')"><u>ab</u></button>
          <button type="button" class="ks-opt" :aria-pressed="q.regex" title="Use regular expression (Alt R)" aria-label="Use regular expression" @click="toggle('regex')">.*</button>
        </div>
        <div class="ks-field">
          <input ref="replaceInput" v-model="q.replace" class="ks-in" spellcheck="false" placeholder="Replace" aria-label="Replace" @input="replaceOn = true" />
          <button v-if="replaceOn" type="button" class="ks-opt" title="Hide the replace preview" aria-label="Hide the replace preview" @click="replaceOn = false; q.replace = ''"><UiIcon name="close" /></button>
          <button v-if="replaceOn" type="button" class="ks-opt wide" :disabled="!canReplace" title="Replace all checked" aria-label="Replace all checked" @click="askReplace">Replace all</button>
        </div>
      <template v-if="showDetails">
        <label class="ks-lbl">Files to include<input v-model="q.include" class="ks-in" spellcheck="false" placeholder="e.g. *.php, src/**" /></label>
        <label class="ks-lbl">Files to exclude<input v-model="q.exclude" class="ks-in" spellcheck="false" placeholder="e.g. tests/**, *.min.js" /></label>
      </template>
    </div>
    <p v-if="state === 'error'" class="ks-msg err" role="alert">{{ error }}</p>
    <template v-else>
      <p v-if="state === 'searching'" class="ks-msg on" role="status"><span class="ks-spin" aria-hidden="true"></span>Searching {{ where }}</p>
      <p v-else-if="state === 'done' && !results.length && !summary" class="ks-msg on" role="status">No results for "{{ q.pattern }}" in {{ where }}</p>
      <p v-if="state === 'searching'" class="ks-msg">Results appear as they are found. Esc stops.</p>
      <p v-else class="ks-msg">
        <template v-if="state === 'idle'">Type to search every file in {{ where }}. </template>
        {{ q.ignored ? 'Files in .gitignore are searched too.' : 'Files in .gitignore are skipped.' }}
        <button type="button" class="ks-link" @click="q.ignored = !q.ignored">{{ q.ignored ? 'Skip them' : 'Search them too' }}</button>
      </p>
      <p v-if="summary" class="ks-msg on" role="status">{{ summary }}<template v-if="replacing && ready && results.length"> · {{ plan.matches.toLocaleString('en-US') }} selected</template><button v-if="folded && results.length" type="button" class="ks-link ks-all" @click="expandAll">Expand all</button></p>
    </template>
    <SearchResults
      :results="results" :multi="roots.length > 1" :replacing="replacing" :closed="closedRoots" @root="toggleRoot" @open="openHit" @file="setFile" @hit="setHit" @more="showMore" @toggle="toggleFile" @dismiss="dismissFile"
    />
    <div v-if="confirm" class="ke-scrim">
      <div class="ke-modal" role="alertdialog" aria-modal="true" aria-labelledby="ks-c-t" @keydown.esc.stop="confirm = null">
        <h2 id="ks-c-t">Replace {{ confirm.matches.toLocaleString('en-US') }} occurrence{{ confirm.matches === 1 ? '' : 's' }} in {{ confirm.files.length }} file{{ confirm.files.length === 1 ? '' : 's' }}?</h2>
        <p v-if="confirm.unseen" class="ks-unseen">{{ confirm.unseen.toLocaleString('en-US') }} of them {{ confirm.unseen === 1 ? 'is' : 'are' }} not visible in the list: in a folded file, past Show more, or further along a long line. Cancel to check them first.</p>
        <p>Files that are open change in the editor and stay unsaved. Other files are written now; undo with your version control.</p>
        <div class="acts">
          <button type="button" class="ke-btn" @click="confirm = null">Cancel</button>
          <button v-focus type="button" class="ke-btn pri" @click="doReplace">Replace</button>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.ks { display: flex; flex-direction: column; min-height: 0; height: 100%; }
.ks-sh { height: 34px; flex: none; display: flex; align-items: center; gap: 6px; padding: 0 6px 0 14px; font-size: 12px; font-weight: 600; color: var(--muted); }
.ks-sp { flex: 1; }
.ks-icon { width: 24px; height: 22px; display: inline-flex; align-items: center; justify-content: center; border: 0; border-radius: 4px; background: none; color: var(--muted); cursor: pointer; }
.ks-icon:hover:not(:disabled), .ks-icon[aria-pressed="true"] { background: var(--surface2); color: var(--text); }
.ks-icon:disabled { opacity: .4; cursor: default; }
.ks-form { padding: 0 10px 6px; display: flex; flex-direction: column; gap: 6px; }
.ks-field { min-width: 0; display: flex; align-items: center; gap: 2px; height: 28px; box-sizing: border-box; padding: 0 3px 0 2px; border: 1px solid var(--border-strong); border-radius: 6px; background: var(--bg); }
.ks-field:focus-within { border-color: var(--accent); }
.ks-field.bad { border-color: var(--red); }
.ks-in { flex: 1; min-width: 0; height: 24px; box-sizing: border-box; padding: 0 6px; border: 0; background: none; color: var(--text); font: 13px var(--font-sans); outline: none; }
.ks-lbl { display: flex; flex-direction: column; gap: 2px; font-size: 11px; color: var(--muted); }
.ks-lbl .ks-in { border: 1px solid var(--border-strong); border-radius: 4px; background: var(--bg); }
.ks-lbl .ks-in:focus { border-color: var(--accent); }
.ks-opt { height: 20px; min-width: 22px; padding: 0 4px; border: 1px solid transparent; border-radius: 3px; background: none; color: var(--muted); font: 600 11px var(--font-sans); cursor: pointer; }
.ks-opt.wide { padding: 0 6px; font-weight: 500; }
.ks-opt[aria-pressed="true"] { color: var(--text); background: color-mix(in srgb, var(--accent) 18%, transparent); border-color: var(--accent); }
.ks-opt:hover:not(:disabled) { color: var(--text); }
.ks-opt:disabled { opacity: .4; cursor: default; }
.ks-link:focus-visible, .ks-opt:focus-visible, .ks-icon:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ks-msg { margin: 2px 14px 6px; color: var(--muted); font-size: 12px; }
.ks-msg.on { display: flex; align-items: center; gap: 6px; color: var(--text); overflow-wrap: anywhere; }
.ke-modal .ks-unseen { margin-bottom: 8px; color: var(--amber); }
.ks-link { padding: 0; border: 0; border-radius: 3px; background: none; color: var(--accent); font: inherit; cursor: pointer; }
.ks-all { margin-left: auto; flex: none; }
.ks-link:hover { text-decoration: underline; }
.ks-spin { width: 12px; height: 12px; flex: none; box-sizing: border-box; border: 1.5px solid var(--border-strong); border-top-color: var(--text); border-radius: 50%; animation: ks-spin .8s linear infinite; }
@keyframes ks-spin { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .ks-spin { animation-duration: 2.4s; } }
.ks-msg.err { color: var(--red); }
</style>
