<script setup lang="ts">
// Search seluruh workspace (MVP 2): regex, huruf besar/kecil, kata utuh,
// include/exclude glob, dan Replace dengan pratinjau per baris (centang
// file atau baris yang ikut diganti). Hasil datang bertahap dari Rust.
import { computed, nextTick, onBeforeUnmount, reactive, ref, shallowRef, triggerRef, watch } from 'vue'
import { searchWorkspace, cancelSearch, type SearchHit, type SearchMsg } from './api'
import type { LineEdit } from './edits'
import UiIcon from '@/components/ui/UiIcon.vue'
import { rootFor } from './paths'
import { searchError } from './searchText'
import SearchResults, { type FileRes } from './SearchResults.vue'

const props = defineProps<{
  rootName: string
  roots: string[]
  /** Path tampilan relatif (dengan nama folder bila workspace). */
  rel: (path: string) => string
  apply: (files: { path: string; edits: LineEdit[] }[]) => Promise<{ files: number; replaced: number; skipped: number }>
}>()
const emit = defineEmits<{ open: [path: string, line: number, col: number, endCol: number]; toast: [text: string] }>()

const q = reactive({ pattern: '', replace: '', include: '', exclude: '', regex: false, caseSensitive: false, wholeWord: false, ignored: false })
/** Pratinjau dan centang Replace: setelah kotak Replace dipakai (kosong berarti menghapus). */
const replaceOn = ref(false)
const showDetails = ref(false)
const results = shallowRef<FileRes[]>([])
const state = ref<'idle' | 'searching' | 'done' | 'error'>('idle')
const summary = ref('')
const error = ref('')
const confirm = ref<{ files: number; matches: number } | null>(null)
const input = ref<HTMLInputElement | null>(null)
const replaceInput = ref<HTMLInputElement | null>(null)
let runId = 0
let timer = 0

const replacing = computed(() => replaceOn.value && !!q.pattern)
const where = computed(() => (props.roots.length > 1 ? `${props.roots.length} folders` : props.rootName))
const total = computed(() => results.value.reduce((n, f) => n + f.hits.reduce((m, h) => m + h.ranges.length, 0), 0))

function run(): void {
  window.clearTimeout(timer)
  const id = ++runId
  results.value = []
  error.value = ''
  if (!q.pattern) {
    state.value = 'idle'
    summary.value = ''
    void cancelSearch().catch(() => {})
    return
  }
  state.value = 'searching'
  summary.value = ''
  const pending: FileRes[] = []
  let flush = 0
  const push = () => {
    flush = 0
    if (id !== runId || !pending.length) return
    results.value = [...results.value, ...pending.splice(0)].sort((a, b) => a.rel.localeCompare(b.rel))
  }
  const onMsg = (m: SearchMsg) => {
    if (id !== runId) return
    if ('file' in m) {
      pending.push({ path: m.file, rel: props.rel(m.file), root: rootFor(props.roots, m.file) ?? '', hits: m.hits, open: true, off: new Set(), skip: false })
      if (!flush) flush = window.setTimeout(push, 60)
    } else if ('done' in m) {
      push()
      if (m.cancelled) return
      state.value = 'done'
      const open = results.value.length <= 50 && m.matches <= 2000
      if (!open) for (const f of results.value) f.open = false
      triggerRef(results)
      summary.value = m.matches
        ? `${m.matches} result${m.matches === 1 ? '' : 's'} in ${m.files} file${m.files === 1 ? '' : 's'}${m.truncated ? '. Showing the first 20,000; narrow the search.' : ''}`
        : ''
    } else {
      state.value = 'error'
      error.value = searchError(m.error)
    }
  }
  void searchWorkspace({ ...q, replace: replaceOn.value ? q.replace : null }, onMsg).catch((e) => {
    if (id !== runId) return
    state.value = 'error'
    error.value = String(e)
  })
}
/** Esc: berhenti, hasil yang sudah ada tetap tampil. */
function stop(): void {
  if (state.value !== 'searching') return
  runId++
  void cancelSearch().catch(() => {})
  state.value = 'done'
  summary.value = `Stopped. ${total.value} result${total.value === 1 ? '' : 's'} so far.`
}
function schedule(): void {
  window.clearTimeout(timer)
  timer = window.setTimeout(run, 300)
}
watch(() => [q.pattern, q.include, q.exclude, q.regex, q.caseSensitive, q.wholeWord, q.ignored], schedule)
watch(() => [q.replace, replaceOn.value], () => { if (q.pattern) schedule() })

function toggle(key: 'regex' | 'caseSensitive' | 'wholeWord'): void {
  q[key] = !q[key]
}

function openHit(f: FileRes, h: SearchHit): void {
  const [s, e] = h.ranges[0]
  emit('open', f.path, h.line + 1, s + 1, e + 1)
}
function setFile(f: FileRes, on: boolean): void {
  f.skip = !on
  f.off.clear()
  triggerRef(results)
}
function setHit(f: FileRes, i: number, on: boolean): void {
  if (on) f.off.delete(i)
  else f.off.add(i)
  if (on) f.skip = false
  triggerRef(results)
}
function toggleFile(f: FileRes): void {
  f.open = !f.open
  triggerRef(results)
}
function dismissFile(f: FileRes): void {
  results.value = results.value.filter((x) => x !== f)
}

function selected(): { path: string; edits: LineEdit[] }[] {
  const out: { path: string; edits: LineEdit[] }[] = []
  for (const f of results.value) {
    if (f.skip) continue
    const edits: LineEdit[] = []
    f.hits.forEach((h, i) => {
      if (f.off.has(i) || !h.replaced) return
      h.ranges.forEach(([s, e], k) => edits.push({ line: h.line, from: s, to: e, found: h.found[k], text: h.replaced![k] }))
    })
    if (edits.length) out.push({ path: f.path, edits })
  }
  return out
}
function askReplace(): void {
  const list = selected()
  if (!list.length) return
  confirm.value = { files: list.length, matches: list.reduce((n, f) => n + f.edits.length, 0) }
}
async function doReplace(): Promise<void> {
  confirm.value = null
  const list = selected()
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
/** Alt C / Alt W / Alt R seperti VS Code. */
function formKey(e: KeyboardEvent): void {
  if (!e.altKey || e.ctrlKey) return
  const k = e.key.toLowerCase()
  const map: Record<string, 'caseSensitive' | 'wholeWord' | 'regex'> = { c: 'caseSensitive', w: 'wholeWord', r: 'regex' }
  if (map[k]) { e.preventDefault(); toggle(map[k]) }
}
defineExpose({ focus, refresh })
onBeforeUnmount(() => { window.clearTimeout(timer); runId++ })
</script>

<template>
  <section class="ks" aria-label="Search">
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
          <input ref="input" v-model="q.pattern" class="ks-in" spellcheck="false" placeholder="Search" aria-label="Search" :aria-invalid="state === 'error'" @keydown.enter.prevent="run" @keydown.esc="stop" />
          <button type="button" class="ks-opt" :aria-pressed="q.caseSensitive" title="Match case (Alt C)" aria-label="Match case" @click="toggle('caseSensitive')">Aa</button>
          <button type="button" class="ks-opt" :aria-pressed="q.wholeWord" title="Match whole word (Alt W)" aria-label="Match whole word" @click="toggle('wholeWord')"><u>ab</u></button>
          <button type="button" class="ks-opt" :aria-pressed="q.regex" title="Use regular expression (Alt R)" aria-label="Use regular expression" @click="toggle('regex')">.*</button>
        </div>
        <div class="ks-field">
          <input ref="replaceInput" v-model="q.replace" class="ks-in" spellcheck="false" placeholder="Replace" aria-label="Replace" @input="replaceOn = true" />
          <button v-if="replaceOn" type="button" class="ks-opt" title="Hide the replace preview" aria-label="Hide the replace preview" @click="replaceOn = false; q.replace = ''"><UiIcon name="close" /></button>
          <button v-if="replaceOn" type="button" class="ks-opt wide" :disabled="!total || state === 'searching'" title="Replace all checked" aria-label="Replace all checked" @click="askReplace">Replace all</button>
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
      <p v-if="summary" class="ks-msg on" role="status">{{ summary }}</p>
    </template>
    <SearchResults
      :results="results" :multi="roots.length > 1" :replacing="replacing" @open="openHit" @file="setFile" @hit="setHit" @toggle="toggleFile" @dismiss="dismissFile"
    />
    <div v-if="confirm" class="ke-scrim">
      <div class="ke-modal" role="alertdialog" aria-modal="true" aria-labelledby="ks-c-t" @keydown.esc="confirm = null">
        <h2 id="ks-c-t">Replace {{ confirm.matches }} occurrence{{ confirm.matches === 1 ? '' : 's' }} in {{ confirm.files }} file{{ confirm.files === 1 ? '' : 's' }}?</h2>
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
.ks-link { padding: 0; border: 0; border-radius: 3px; background: none; color: var(--accent); font: inherit; cursor: pointer; }
.ks-link:hover { text-decoration: underline; }
.ks-spin { width: 12px; height: 12px; flex: none; box-sizing: border-box; border: 1.5px solid var(--border-strong); border-top-color: var(--text); border-radius: 50%; animation: ks-spin .8s linear infinite; }
@keyframes ks-spin { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .ks-spin { animation-duration: 2.4s; } }
.ks-msg.err { color: var(--red); }
</style>
