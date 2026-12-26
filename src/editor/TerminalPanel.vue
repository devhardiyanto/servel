<script setup lang="ts">
// Panel terminal. xterm.js dimuat saat terminal pertama dibuka.
import { nextTick, onBeforeUnmount, onMounted, ref, shallowRef, triggerRef } from 'vue'
import { Channel, invoke } from '@tauri-apps/api/core'
import type { Terminal } from '@xterm/xterm'
import type { FitAddon } from '@xterm/addon-fit'
import '@xterm/xterm/css/xterm.css'
import { CODE_FONT } from './theme'
import { errorText } from './api'
import ContextMenu, { type MenuItem } from './ContextMenu.vue'

const props = defineProps<{ folderName: string; fontSize?: number }>()
const emit = defineEmits<{ hide: []; error: [string] }>()

interface Tab { key: number; id: number | null; term: Terminal; fit: FitAddon; el: HTMLElement; exited: boolean; title: string }
export interface TermOpts { title?: string; cwd?: string; command?: string }
const tabs = shallowRef<Tab[]>([])
const current = ref(0)
const host = ref<HTMLElement | null>(null)
const renaming = ref<{ key: number; value: string } | null>(null)
const menu = ref<{ x: number; y: number; items: MenuItem[] } | null>(null)
let seq = 0

/** Pesan pty: ArrayBuffer (byte keluaran) atau `{ exit }` saat shell keluar. */
type Msg = ArrayBuffer | Uint8Array | number[] | { exit: number | null }
function bytes(m: Msg): Uint8Array | null {
  if (m instanceof ArrayBuffer) return new Uint8Array(m)
  if (m instanceof Uint8Array) return m
  if (Array.isArray(m)) return Uint8Array.from(m)
  return null
}

async function add(opts: TermOpts = {}, focus = true): Promise<void> {
  // xterm mengukur lebar huruf sekali saat dibuka, jadi font harus sudah dimuat.
  const [{ Terminal }, { FitAddon }] = await Promise.all([
    import('@xterm/xterm'), import('@xterm/addon-fit'), document.fonts?.load(`13px ${CODE_FONT}`).catch(() => []),
  ])
  await nextTick()
  if (!host.value) return
  const css = getComputedStyle(document.documentElement)
  const v = (name: string, fallback: string) => css.getPropertyValue(name).trim() || fallback
  const term = new Terminal({
    fontFamily: CODE_FONT,
    fontSize: props.fontSize ?? 13,
    cursorBlink: true,
    scrollback: 5000,
    screenReaderMode: false,
    theme: { background: v('--bg', '#15171b'), foreground: v('--text', '#e9eaee'), cursor: v('--text', '#e9eaee'), selectionBackground: 'rgba(111,195,234,.3)' },
  })
  const fit = new FitAddon()
  term.loadAddon(fit)
  const el = document.createElement('div')
  el.className = 'kt-term'
  el.setAttribute('role', 'tabpanel')
  host.value.appendChild(el)
  term.open(el)
  const tab: Tab = { key: ++seq, id: null, term, fit, el, exited: false, title: opts.title ?? `${tabs.value.length + 1}: ${props.folderName}` }
  el.id = `kt-panel-${tab.key}`
  tabs.value = [...tabs.value, tab]
  show(tabs.value.length - 1, focus)
  // Ctrl C menyalin bila ada teks terpilih (seperti VS Code); tanpa pilihan
  // diteruskan ke shell sebagai interupsi.
  term.attachCustomKeyEventHandler((e) => {
    if (e.type === 'keydown' && e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === 'c' && term.hasSelection()) {
      void navigator.clipboard.writeText(term.getSelection())
      term.clearSelection()
      return false
    }
    return true
  })
  const ch = new Channel<Msg>()
  ch.onmessage = (m) => {
    const b = bytes(m)
    if (b) term.write(b)
    else {
      tab.exited = true
      triggerRef(tabs)
      term.write('\r\n\x1b[2mThe shell ended. Close this terminal or open a new one.\x1b[0m\r\n')
    }
  }
  try {
    tab.id = await invoke<number>('term_open', { cols: term.cols, rows: term.rows, cwd: opts.cwd ?? null, command: opts.command ?? null, onData: ch })
  } catch (e) {
    emit('error', `Couldn't open a terminal: ${errorText(e)}`)
    close(tabs.value.indexOf(tab))
    return
  }
  term.onData((data) => { if (tab.id !== null && !tab.exited) void invoke('term_write', { id: tab.id, data }).catch(() => {}) })
  term.onResize(({ cols, rows }) => { if (tab.id !== null && !tab.exited) void invoke('term_resize', { id: tab.id, cols, rows }).catch(() => {}) })
  if (focus) term.focus()
}

function show(i: number, focus = true): void {
  current.value = i
  tabs.value.forEach((t, j) => { t.el.style.display = j === i ? 'block' : 'none' })
  const t = tabs.value[i]
  if (t) requestAnimationFrame(() => { t.fit.fit(); if (focus) t.term.focus() })
}

function close(i: number): void {
  const t = tabs.value[i]
  if (!t) return
  if (t.id !== null) void invoke('term_close', { id: t.id }).catch(() => {})
  t.term.dispose()
  t.el.remove()
  tabs.value = tabs.value.filter((_, j) => j !== i)
  if (!tabs.value.length) {
    emit('hide')
    return
  }
  show(Math.min(i, tabs.value.length - 1))
}

/** Hentikan proses shell tanpa menutup tab (output tetap bisa dibaca). */
function kill(i: number): void {
  const t = tabs.value[i]
  if (!t || t.id === null || t.exited) return
  void invoke('term_close', { id: t.id }).catch(() => {})
  t.exited = true
  triggerRef(tabs)
  t.term.write('\r\n\x1b[2mKilled. Close this terminal or open a new one.\x1b[0m\r\n')
}

function startRename(i: number): void {
  const t = tabs.value[i]
  if (t) renaming.value = { key: t.key, value: t.title }
}
function endRename(ok: boolean): void {
  const r = renaming.value
  renaming.value = null
  if (!r) return
  const t = tabs.value.find((x) => x.key === r.key)
  if (t && ok && r.value.trim()) {
    t.title = r.value.trim()
    triggerRef(tabs)
  }
  if (t) t.term.focus()
}
function tabMenu(ev: MouseEvent, i: number): void {
  menu.value = {
    x: ev.clientX, y: ev.clientY,
    items: [
      { label: 'Rename…', keys: 'F2', run: () => startRename(i) },
      { label: 'Kill', disabled: !!tabs.value[i]?.exited, run: () => kill(i) },
      { label: 'Close', run: () => close(i) },
      { sep: true, label: '' },
      { label: 'Clear', run: () => tabs.value[i]?.term.clear() },
    ],
  }
}
function tabKey(e: KeyboardEvent, i: number): void {
  const n = tabs.value.length
  if (e.key === 'F2') { e.preventDefault(); startRename(i) }
  else if (e.key === 'Delete') { e.preventDefault(); close(i) }
  else if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
    e.preventDefault()
    const j = (i + (e.key === 'ArrowRight' ? 1 : -1) + n) % n
    current.value = j
    void nextTick(() => (document.querySelector(`[data-tt="${tabs.value[j]?.key}"]`) as HTMLElement | null)?.focus())
  } else if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); show(i) }
}
const vSelect = { mounted: (el: HTMLInputElement) => { el.focus(); el.select() } }

/** Dipanggil saat panel ditampilkan: buka terminal pertama atau fokuskan yang ada. */
function reveal(focus = true): void {
  if (!tabs.value.length) void add({}, focus)
  else show(current.value, focus)
}
/** Ukuran huruf ikut Settings › Editor. */
function setFontSize(px: number): void {
  for (const t of tabs.value) {
    t.term.options.fontSize = px
    t.fit.fit()
  }
}
defineExpose({ reveal, add, setFontSize })

let ro: ResizeObserver | null = null
onMounted(() => {
  ro = new ResizeObserver(() => tabs.value[current.value]?.fit.fit())
  if (host.value) ro.observe(host.value)
})
onBeforeUnmount(() => {
  ro?.disconnect()
  for (const t of tabs.value) {
    if (t.id !== null) void invoke('term_close', { id: t.id }).catch(() => {})
    t.term.dispose()
  }
})
</script>

<template>
  <section class="kt" aria-label="Terminal">
    <div class="kt-head">
      <div class="kt-tabs" role="tablist" aria-label="Terminals">
        <template v-for="(t, i) in tabs" :key="t.key">
          <input
            v-if="renaming?.key === t.key" v-model="renaming.value" v-select class="kt-ren" aria-label="Terminal name" spellcheck="false"
            @keydown.enter.prevent="endRename(true)" @keydown.esc.prevent.stop="endRename(false)" @blur="endRename(true)"
          />
          <button
            v-else type="button" role="tab" class="kt-tab" :class="{ on: i === current, ended: t.exited }" :data-tt="t.key"
            :aria-selected="i === current" :aria-controls="`kt-panel-${t.key}`" :tabindex="i === current ? 0 : -1"
            :title="`${t.title}. Double-click or F2 to rename`" @click="show(i)" @dblclick="startRename(i)" @keydown="tabKey($event, i)" @contextmenu.prevent="tabMenu($event, i)"
          >{{ t.title }}<span v-if="t.exited"> · ended</span></button>
        </template>
        <span v-if="!tabs.length" class="kt-none">No terminal open</span>
      </div>
      <span class="kt-sp"></span>
      <button type="button" class="kt-icon" aria-label="New terminal" title="New terminal (Ctrl Shift `)" @click="add()">+</button>
      <button v-if="tabs.length" type="button" class="kt-icon" aria-label="Kill this terminal" title="Kill the running shell" :disabled="tabs[current]?.exited" @click="kill(current)">
        <svg viewBox="0 0 16 16" width="12" height="12" fill="currentColor" aria-hidden="true"><rect x="3.5" y="3.5" width="9" height="9" rx="1"/></svg>
      </button>
      <button v-if="tabs.length" type="button" class="kt-icon" aria-label="Close this terminal" title="Close this terminal" @click="close(current)"><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5"/></svg></button>
    </div>
    <div ref="host" class="kt-host"></div>
    <ContextMenu v-if="menu" :items="menu.items" :x="menu.x" :y="menu.y" label="Terminal" @close="menu = null" />
  </section>
</template>

<style scoped>
.kt { height: 100%; display: flex; flex-direction: column; background: var(--bg); }
.kt-head { height: 30px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 8px 0 10px; border-bottom: 1px solid var(--border); font-size: 12px; }
.kt-tabs { display: flex; gap: 2px; overflow-x: auto; align-items: center; }
.kt-tab { height: 22px; padding: 0 8px; border: 0; border-radius: 4px; background: none; color: var(--muted); font: 12px var(--font-sans); cursor: pointer; white-space: nowrap; }
.kt-tab.on { background: var(--surface2); color: var(--text); }
.kt-tab.ended { color: var(--faint); }
.kt-none { color: var(--muted); }
.kt-ren { height: 22px; width: 160px; box-sizing: border-box; padding: 0 6px; border: 1px solid var(--accent); border-radius: 4px; background: var(--bg); color: var(--text); font: 12px var(--font-sans); outline: none; }
.kt-tab:focus-visible, .kt-icon:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.kt-sp { flex: 1; }
.kt-icon { width: 26px; height: 22px; display: inline-flex; align-items: center; justify-content: center; border: 0; border-radius: 4px; background: none; color: var(--muted); cursor: pointer; font-size: 14px; }
.kt-icon:hover:not(:disabled) { background: var(--surface2); color: var(--text); }
.kt-icon:disabled { opacity: .4; cursor: default; }
.kt-host { flex: 1; min-height: 0; padding: 4px 0 0 10px; }
.kt-host :deep(.kt-term) { height: 100%; }
</style>
