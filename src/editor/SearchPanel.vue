<script setup lang="ts">
// Search seluruh workspace (MVP 2): regex, huruf besar/kecil, kata utuh,
// include/exclude glob, dan Replace dengan pratinjau per baris (centang
// file atau baris yang ikut diganti). Hasil datang bertahap dari Rust.
import { computed, nextTick, onBeforeUnmount, reactive, ref, shallowRef, triggerRef, watch } from 'vue'
import { searchWorkspace, cancelSearch, type SearchHit, type SearchMsg } from './api'
import type { LineEdit } from './edits'
import { baseName } from './paths'

const props = defineProps<{
  rootName: string
  /** Path tampilan relatif (dengan nama folder bila workspace). */
  rel: (path: string) => string
  apply: (files: { path: string; edits: LineEdit[] }[]) => Promise<{ files: number; replaced: number; skipped: number }>
}>()
const emit = defineEmits<{ open: [path: string, line: number, col: number, endCol: number]; toast: [text: string] }>()

interface FileRes { path: string; rel: string; hits: SearchHit[]; open: boolean; off: Set<number>; skip: boolean }
const q = reactive({ pattern: '', replace: '', include: '', exclude: '', regex: false, caseSensitive: false, wholeWord: false })
const showReplace = ref(false)
const showDetails = ref(false)
const results = shallowRef<FileRes[]>([])
const state = ref<'idle' | 'searching' | 'done' | 'error'>('idle')
const summary = ref('')
const error = ref('')
const confirm = ref<{ files: number; matches: number } | null>(null)
const input = ref<HTMLInputElement | null>(null)
const listEl = ref<HTMLElement | null>(null)
let runId = 0
let timer = 0

/** File yang ditampilkan per hasil: sisanya ditulis sebagai angka. */
const HITS_SHOWN = 200

const replacing = computed(() => showReplace.value)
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
      pending.push({ path: m.file, rel: props.rel(m.file), hits: m.hits, open: true, off: new Set(), skip: false })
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
        : 'No results. Check the options, include and exclude.'
    } else {
      state.value = 'error'
      error.value = m.error.replace(/^[a-z-]+:\s*/, '')
    }
  }
  void searchWorkspace({ ...q, replace: showReplace.value ? q.replace : null }, onMsg).catch((e) => {
    if (id !== runId) return
    state.value = 'error'
    error.value = String(e)
  })
}
function schedule(): void {
  window.clearTimeout(timer)
  timer = window.setTimeout(run, 300)
}
watch(() => [q.pattern, q.include, q.exclude, q.regex, q.caseSensitive, q.wholeWord], schedule)
watch(() => [q.replace, showReplace.value], () => { if (q.pattern) schedule() })

function toggle(key: 'regex' | 'caseSensitive' | 'wholeWord'): void {
  q[key] = !q[key]
}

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

// Panah atas/bawah di daftar hasil.
function listKey(e: KeyboardEvent): void {
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
  const items = Array.from(listEl.value?.querySelectorAll<HTMLElement>('[data-nav]') ?? [])
  const i = items.indexOf(document.activeElement as HTMLElement)
  const next = items[Math.max(0, Math.min(items.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))]
  if (next) { e.preventDefault(); next.focus() }
}

/** Fokus ke kotak cari, opsional dengan teks (pilihan di editor). */
function focus(text?: string, replace?: boolean): void {
  if (text && !text.includes('\n')) q.pattern = text
  if (replace) showReplace.value = true
  void nextTick(() => { input.value?.focus(); input.value?.select() })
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
      <div class="ks-row">
        <button type="button" class="ks-tg" :aria-expanded="showReplace" aria-label="Toggle replace" title="Toggle replace (Ctrl Shift H)" @click="showReplace = !showReplace">{{ showReplace ? '▾' : '▸' }}</button>
        <div class="ks-field">
          <input ref="input" v-model="q.pattern" class="ks-in" spellcheck="false" placeholder="Search" aria-label="Search" :aria-invalid="state === 'error'" @keydown.enter.prevent="run" />
          <button type="button" class="ks-opt" :aria-pressed="q.caseSensitive" title="Match case (Alt C)" aria-label="Match case" @click="toggle('caseSensitive')">Aa</button>
          <button type="button" class="ks-opt" :aria-pressed="q.wholeWord" title="Match whole word (Alt W)" aria-label="Match whole word" @click="toggle('wholeWord')"><u>ab</u></button>
          <button type="button" class="ks-opt" :aria-pressed="q.regex" title="Use regular expression (Alt R)" aria-label="Use regular expression" @click="toggle('regex')">.*</button>
        </div>
      </div>
      <div v-if="showReplace" class="ks-row">
        <span class="ks-tg" aria-hidden="true"></span>
        <div class="ks-field">
          <input v-model="q.replace" class="ks-in" spellcheck="false" placeholder="Replace" aria-label="Replace" />
          <button type="button" class="ks-opt wide" :disabled="!total || state === 'searching'" title="Replace all checked" aria-label="Replace all checked" @click="askReplace">Replace all</button>
        </div>
      </div>
      <template v-if="showDetails">
        <label class="ks-lbl">Files to include<input v-model="q.include" class="ks-in" spellcheck="false" placeholder="e.g. *.php, src/**" /></label>
        <label class="ks-lbl">Files to exclude<input v-model="q.exclude" class="ks-in" spellcheck="false" placeholder="e.g. tests/**, *.min.js" /></label>
      </template>
    </div>
    <p v-if="state === 'searching'" class="ks-msg" role="status">Searching…</p>
    <p v-else-if="state === 'error'" class="ks-msg err" role="alert">{{ error }}</p>
    <p v-else-if="summary" class="ks-msg" role="status">{{ summary }}</p>
    <p v-else-if="state === 'idle'" class="ks-msg">Type to search every file in {{ rootName }}. Files in .gitignore are skipped.</p>
    <div ref="listEl" class="ks-list" role="tree" aria-label="Search results" @keydown="listKey">
      <div v-for="f in results" :key="f.path" class="ks-file" role="treeitem" :aria-expanded="f.open">
        <div class="ks-fh">
          <input v-if="replacing" type="checkbox" class="ks-cb" :checked="!f.skip" :aria-label="`Replace in ${f.rel}`" @change="setFile(f, ($event.target as HTMLInputElement).checked)" />
          <button type="button" class="ks-fb" data-nav :title="f.path" @click="toggleFile(f)">
            <span class="ks-caret" aria-hidden="true">{{ f.open ? '▾' : '▸' }}</span>
            <span class="ks-fn">{{ baseName(f.path) }}</span>
            <span class="ks-fd">{{ f.rel.includes('/') ? f.rel.slice(0, f.rel.lastIndexOf('/')) : '' }}</span>
            <span class="ks-n">{{ f.hits.reduce((n, h) => n + h.ranges.length, 0) }}</span>
          </button>
          <button type="button" class="ks-x" :aria-label="`Dismiss ${f.rel}`" title="Dismiss" @click="dismissFile(f)">×</button>
        </div>
        <div v-if="f.open" role="group">
          <div v-for="(h, i) in f.hits.slice(0, HITS_SHOWN)" :key="h.line" class="ks-hit">
            <input v-if="replacing" type="checkbox" class="ks-cb" :checked="!f.skip && !f.off.has(i)" :aria-label="`Replace on line ${h.line + 1}`" @change="setHit(f, i, ($event.target as HTMLInputElement).checked)" />
            <button type="button" class="ks-hb" data-nav :title="`Line ${h.line + 1}`" @click="openHit(f, h)">
              <span class="ks-ln">{{ h.line + 1 }}</span>
              <span class="ks-pv"><template v-for="(s, k) in segments(h)" :key="k"><template v-if="s.m === undefined">{{ s.t }}</template><template v-else-if="replacing && h.replaced"><del>{{ s.t }}</del><ins>{{ h.replaced[s.m] }}</ins></template><mark v-else>{{ s.t }}</mark></template></span>
            </button>
          </div>
          <p v-if="f.hits.length > HITS_SHOWN" class="ks-more">{{ f.hits.length - HITS_SHOWN }} more lines in this file</p>
        </div>
      </div>
    </div>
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
.ks-form { padding: 0 10px 6px 4px; display: flex; flex-direction: column; gap: 4px; }
.ks-row { display: flex; align-items: center; gap: 2px; }
.ks-tg { width: 18px; height: 24px; flex: none; border: 0; background: none; color: var(--muted); cursor: pointer; font-size: 10px; padding: 0; }
.ks-field { flex: 1; min-width: 0; display: flex; align-items: center; gap: 2px; height: 26px; padding: 0 3px 0 0; border: 1px solid var(--border-strong); border-radius: 4px; background: var(--bg); }
.ks-field:focus-within { border-color: var(--accent); }
.ks-in { flex: 1; min-width: 0; height: 24px; box-sizing: border-box; padding: 0 6px; border: 0; background: none; color: var(--text); font: 13px var(--font-sans); outline: none; }
.ks-in[aria-invalid="true"] { color: var(--red); }
.ks-lbl { display: flex; flex-direction: column; gap: 2px; margin-left: 20px; font-size: 11px; color: var(--muted); }
.ks-lbl .ks-in { border: 1px solid var(--border-strong); border-radius: 4px; background: var(--bg); }
.ks-lbl .ks-in:focus { border-color: var(--accent); }
.ks-opt { height: 20px; min-width: 22px; padding: 0 4px; border: 1px solid transparent; border-radius: 3px; background: none; color: var(--muted); font: 600 11px var(--font-sans); cursor: pointer; }
.ks-opt.wide { padding: 0 6px; font-weight: 500; }
.ks-opt[aria-pressed="true"] { color: var(--text); background: color-mix(in srgb, var(--accent) 18%, transparent); border-color: var(--accent); }
.ks-opt:hover:not(:disabled) { color: var(--text); }
.ks-opt:disabled { opacity: .4; cursor: default; }
.ks-tg:focus-visible, .ks-opt:focus-visible, .ks-icon:focus-visible, .ks-fb:focus-visible, .ks-hb:focus-visible, .ks-x:focus-visible, .ks-cb:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ks-msg { margin: 2px 14px 6px; color: var(--muted); font-size: 12px; }
.ks-msg.err { color: var(--red); }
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
