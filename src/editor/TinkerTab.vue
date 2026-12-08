<script setup lang="ts">
// Tab Tinker (KE1 K6): scratch PHP per project di kiri, hasil per run di kanan.
// Ctrl Enter / Run mengirim pilihan (atau seluruh isi tab) ke `php artisan
// tinker` project ini lewat Rust; tidak ada yang dijalankan tanpa aksi itu.
// Isi scratch disimpan di storage jendela, bukan sebagai file di project.
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { EditorState, Prec, StateEffect } from '@codemirror/state'
import { EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter, drawSelection } from '@codemirror/view'
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands'
import { bracketMatching, indentOnInput } from '@codemirror/language'
import { closeBrackets, closeBracketsKeymap } from '@codemirror/autocomplete'
import { kovaHighlight, kovaTheme } from './theme'
import {
  MAX_OUTPUT_KB, RUN_TIMEOUT_S, hideTinker, loadScratch, saveScratch, shortCode, tinkerCheck, tinkerRun, tinkerStop,
  type TinkerRun,
} from './tinker'
import { errorText } from './api'

const props = defineProps<{ folder: string; name: string; fileCount: number }>()
const emit = defineEmits<{ open: [path: string, line: number]; close: [] }>()

interface RunView { at: string; result: TinkerRun | null; error: string | null }
const host = ref<HTMLElement | null>(null)
const view = shallowRef<EditorView | null>(null)
const runs = ref<RunView[]>([])
const running = ref(false)
const reason = ref<string | null>(null)
const session = ref<{ running: boolean; php: string | null }>({ running: false, php: null })
const MAX_RUNS = 10

async function check(): Promise<void> {
  try {
    const info = await tinkerCheck(props.folder)
    reason.value = info.reason
    session.value = { running: info.running, php: info.php }
  } catch (e) {
    reason.value = errorText(e)
  }
}

async function run(): Promise<boolean> {
  const v = view.value
  if (!v || running.value) return true
  if (reason.value) { await check(); if (reason.value) return true }
  const sel = v.state.selection.main
  running.value = true
  const at = new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' })
  try {
    const result = await tinkerRun(props.folder, v.state.doc.toString(), sel.from, sel.to)
    runs.value = [{ at, result, error: null }, ...runs.value].slice(0, MAX_RUNS)
  } catch (e) {
    runs.value = [{ at, result: null, error: errorText(e) }, ...runs.value].slice(0, MAX_RUNS)
  } finally {
    running.value = false
    void check()
  }
  return true
}

async function stop(): Promise<void> {
  try { await tinkerStop(props.folder) } catch (e) { runs.value = [{ at: '', result: null, error: errorText(e) }, ...runs.value] }
  void check()
}

/** Pindah kursor ke baris di scratch (dari hasil atau error). */
function goLine(line: number): void {
  const v = view.value
  if (!v) return
  const n = Math.min(Math.max(1, line), v.state.doc.lines)
  const pos = v.state.doc.line(n).from
  v.dispatch({ selection: { anchor: pos }, effects: EditorView.scrollIntoView(pos, { y: 'center' }) })
  v.focus()
}

function mount(): void {
  if (!host.value) return
  const state = EditorState.create({
    doc: loadScratch(props.folder, props.name),
    extensions: [
      Prec.highest(keymap.of([
        { key: 'Mod-Enter', run: () => { void run(); return true } },
        // Scratch tersimpan otomatis; Ctrl S tidak menyimpan file lain yang tersembunyi.
        { key: 'Mod-s', run: () => true },
      ])),
      lineNumbers(), highlightActiveLine(), highlightActiveLineGutter(), drawSelection(), history(), indentOnInput(), bracketMatching(), closeBrackets(),
      keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...historyKeymap, indentWithTab]),
      kovaTheme, kovaHighlight,
      EditorView.contentAttributes.of({ 'aria-label': `Tinker scratch for ${props.name}` }),
      EditorView.updateListener.of((u) => { if (u.docChanged) saveSoon(u.state.doc.toString()) }),
    ],
  })
  view.value = new EditorView({ state, parent: host.value })
  // PHP tanpa `<?php` di awal: grammar mode plain, dimuat terpisah.
  void import('@codemirror/lang-php').then(({ php }) => {
    view.value?.dispatch({ effects: StateEffect.appendConfig.of(php({ plain: true })) })
  })
}

let saveTimer = 0
function saveSoon(text: string): void {
  window.clearTimeout(saveTimer)
  saveTimer = window.setTimeout(() => saveScratch(props.folder, text), 400)
}
function flush(): void {
  window.clearTimeout(saveTimer)
  if (view.value) saveScratch(props.folder, view.value.state.doc.toString())
}

watch(() => props.folder, (now, was) => {
  if (now === was) return
  window.clearTimeout(saveTimer)
  if (view.value && was) saveScratch(was, view.value.state.doc.toString())
  view.value?.destroy()
  view.value = null
  runs.value = []
  mount()
  void check()
})

onMounted(() => { mount(); void check() })
onBeforeUnmount(() => { flush(); view.value?.destroy() })

const php = computed(() => runs.value.find((r) => r.result)?.result?.php ?? session.value.php)
function summary(r: TinkerRun): string {
  const parts = [`${r.ms} ms`]
  if (r.bootedMs !== null) parts.push(`booted Laravel in ${r.bootedMs} ms`)
  return parts.join(' · ')
}

defineExpose({ focus: () => view.value?.focus(), run })
</script>

<template>
  <section class="tk" aria-label="Tinker">
    <div class="tk-tabs" role="tablist" aria-label="Editor">
      <button type="button" role="tab" class="tk-tab" :aria-selected="false" title="Back to the open files" @click="hideTinker()">
        Files<span v-if="fileCount" class="n">{{ fileCount }}</span>
      </button>
      <div class="tk-tab on" role="tab" aria-selected="true" tabindex="0">
        <span class="tk-badge">Tinker</span>
        <span>{{ name }}</span>
        <button type="button" class="x" :aria-label="`Close Tinker for ${name}`" title="Close Tinker (stops the session)" @click="emit('close')">×</button>
      </div>
    </div>
    <div class="tk-bar">
      <span class="tk-crumb">{{ name }} › Tinker scratch</span>
      <span class="sp"></span>
      <span v-if="session.running" class="tk-st" role="status">Session running<template v-if="session.php"> · PHP {{ session.php }}</template></span>
      <span v-else class="tk-st">Not started</span>
      <button v-if="session.running" type="button" class="ke-btn" :disabled="!session.running" title="Stop php artisan tinker. Variables are cleared." @click="stop">Stop</button>
      <button type="button" class="ke-btn pri" :disabled="running || !!reason" :aria-label="running ? 'Running' : 'Run selection or the whole tab (Ctrl Enter)'" @click="run">
        {{ running ? 'Running…' : 'Run' }} <kbd>Ctrl Enter</kbd>
      </button>
    </div>
    <p v-if="reason" class="tk-reason" role="alert">{{ reason }}</p>
    <div class="tk-body">
      <div ref="host" class="tk-ed"></div>
      <div class="tk-res" role="region" aria-label="Tinker results" aria-live="polite">
        <div class="tk-rh">
          <span>Result</span>
          <span v-if="php" class="tk-faint">PHP {{ php }}</span>
        </div>
        <div class="tk-rl">
          <p v-if="running" class="tk-msg" role="status">Running in {{ name }}… stops after {{ RUN_TIMEOUT_S }} s.</p>
          <p v-if="!runs.length && !running" class="tk-msg">
            Nothing ran yet. Write PHP on the left and press Ctrl Enter. The first run starts php artisan tinker for {{ name }}, which boots Laravel and can take a few seconds.
          </p>
          <div v-for="(r, ri) in runs" :key="ri" class="tk-run" :class="{ old: ri > 0 }">
            <div class="tk-rt">
              <span>{{ r.at }}</span>
              <span v-if="r.result" class="tk-faint">{{ summary(r.result) }}</span>
            </div>
            <p v-if="r.error" class="tk-err">{{ r.error }}</p>
            <template v-if="r.result">
              <div v-for="(s, si) in r.result.statements" :key="si" class="tk-s" :class="s.status">
                <button type="button" class="tk-code" :title="`Line ${s.line}: ${s.code}`" @click="goLine(s.line)">› {{ shortCode(s.code) }}</button>
                <pre v-if="s.output" class="tk-out">{{ s.output }}</pre>
                <pre v-if="s.status === 'value'" class="tk-val">= {{ s.value }}</pre>
                <div v-else-if="s.status === 'error' && s.error" class="tk-e">
                  <div class="m">{{ s.error.message }}</div>
                  <div class="w">
                    {{ s.error.class }} ·
                    <button type="button" class="lnk" @click="goLine(s.error.line)">scratch line {{ s.error.line }}</button>
                    <template v-if="s.error.file">
                      · <button type="button" class="lnk" :title="s.error.file" @click="emit('open', s.error.file, s.error.fileLine ?? 1)">{{ s.error.file.split(/[\\/]/).pop() }}:{{ s.error.fileLine }}</button>
                    </template>
                  </div>
                </div>
                <div v-else-if="s.status === 'skipped'" class="tk-faint sm">Not run{{ r.result.timedOut || r.result.ended ? '' : ': an earlier statement failed' }}.</div>
                <div v-if="s.cut" class="tk-faint sm">Cut to 64 KB.</div>
              </div>
              <p v-if="r.result.timedOut" class="tk-err">Stopped after {{ RUN_TIMEOUT_S }} s. Tinker was restarted, so variables from earlier runs are gone.</p>
              <p v-if="r.result.ended" class="tk-err">{{ r.result.ended }} Variables are gone; the next run starts a new session.</p>
              <p v-if="r.result.truncated" class="tk-faint sm">Output was cut at {{ MAX_OUTPUT_KB }} KB.</p>
            </template>
          </div>
        </div>
        <p class="tk-foot">Runs stop after {{ RUN_TIMEOUT_S }} s. Variables stay until you stop Tinker or close this window. Only this PC, never production.</p>
      </div>
    </div>
  </section>
</template>

<style scoped>
.tk { flex: 1; display: flex; flex-direction: column; min-height: 0; background: var(--bg); }
.tk-tabs { height: 34px; flex: none; display: flex; background: var(--surface); border-bottom: 1px solid var(--border); }
.tk-tab { display: flex; align-items: center; gap: 7px; padding: 0 10px 0 12px; border: 0; border-right: 1px solid var(--border); background: none; color: var(--muted); font: 13px var(--font-sans); cursor: pointer; white-space: nowrap; }
.tk-tab:hover { color: var(--text); }
.tk-tab.on { background: var(--bg); color: var(--text); box-shadow: inset 0 2px 0 var(--accent); cursor: default; }
.tk-tab:focus-visible, .tk-tab .x:focus-visible, .tk-code:focus-visible, .lnk:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.tk-tab .n { min-width: 16px; padding: 0 4px; border-radius: 8px; background: var(--surface3); color: var(--text); font-size: 11px; text-align: center; }
.tk-tab .x { width: 20px; height: 20px; border: 0; border-radius: 4px; background: none; color: var(--muted); cursor: pointer; }
.tk-tab .x:hover { background: var(--surface3); color: var(--text); }
.tk-badge { padding: 0 5px; border-radius: 4px; background: rgba(111, 195, 234, .16); color: var(--accent); font-size: 11px; font-weight: 600; }
.tk-bar { height: 32px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 10px 0 14px; font-size: 12px; color: var(--muted); border-bottom: 1px solid var(--border); }
.tk-bar .sp { flex: 1; }
.tk-bar kbd { margin-left: 4px; font: 11px var(--font-sans); opacity: .8; }
.tk-st { white-space: nowrap; }
.tk-reason { margin: 0; padding: 8px 14px; color: var(--amber); font-size: 12px; border-bottom: 1px solid var(--border); }
.tk-body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) minmax(260px, 340px); }
.tk-ed { min-width: 0; min-height: 0; overflow: hidden; }
.tk-ed :deep(.cm-editor) { height: 100%; }
.tk-res { display: flex; flex-direction: column; min-height: 0; border-left: 1px solid var(--border); background: var(--surface); }
.tk-rh { height: 30px; flex: none; display: flex; align-items: center; justify-content: space-between; padding: 0 12px; font-size: 12px; font-weight: 600; color: var(--muted); border-bottom: 1px solid var(--border); }
.tk-rl { flex: 1; min-height: 0; overflow: auto; padding: 6px 0; }
.tk-run { padding: 4px 0 8px; }
.tk-run.old { border-top: 1px solid var(--border); opacity: .8; }
.tk-rt { display: flex; justify-content: space-between; gap: 8px; padding: 0 12px 4px; font-size: 11px; color: var(--muted); }
.tk-s { padding: 2px 12px 6px; font: 12px/18px var(--font-mono); }
.tk-code { display: block; max-width: 100%; padding: 0; border: 0; background: none; color: var(--muted); font: inherit; text-align: left; cursor: pointer; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.tk-code:hover { color: var(--text); }
.tk-out, .tk-val { margin: 2px 0 0; white-space: pre-wrap; word-break: break-word; font: inherit; }
.tk-out { color: var(--muted); }
.tk-val { color: var(--text); }
.tk-e { margin-top: 2px; padding: 4px 8px; border-left: 2px solid var(--red); background: rgba(241, 154, 154, .08); }
.tk-e .m { color: var(--red); white-space: pre-wrap; word-break: break-word; }
.tk-e .w { color: var(--muted); font: 11px var(--font-sans); }
.lnk { padding: 0; border: 0; background: none; color: var(--accent); font: inherit; text-decoration: underline; cursor: pointer; }
.tk-err { margin: 4px 12px; color: var(--red); font-size: 12px; white-space: pre-wrap; }
.tk-msg { margin: 6px 12px; color: var(--muted); font-size: 12px; }
.tk-faint { color: var(--muted); }
.sm { font: 11px var(--font-sans); }
.tk-foot { flex: none; margin: 0; padding: 6px 12px; border-top: 1px solid var(--border); color: var(--muted); font-size: 11px; }
</style>
