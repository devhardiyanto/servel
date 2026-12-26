<script setup lang="ts">
// Panel terminal. xterm.js dimuat saat terminal pertama dibuka.
import { nextTick, onBeforeUnmount, onMounted, ref, shallowRef, triggerRef } from 'vue'
import { Channel, invoke } from '@tauri-apps/api/core'
import type { Terminal } from '@xterm/xterm'
import type { FitAddon } from '@xterm/addon-fit'
import '@xterm/xterm/css/xterm.css'
import { CODE_FONT } from './theme'
import { errorText } from './api'
import UiIcon from '@/components/ui/UiIcon.vue'
import ContextMenu, { type MenuItem } from './ContextMenu.vue'

const props = defineProps<{ active: boolean; folderName: string; fontSize?: number }>()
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
  el.setAttribute('role', 'group')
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
/** Semua terminal, lalu aksi untuk yang sedang tampil. */
function listMenu(ev: MouseEvent): void {
  const i = current.value
  const box = (ev.currentTarget as HTMLElement).getBoundingClientRect()
  menu.value = {
    x: box.left, y: box.bottom + 4,
    items: [
      ...tabs.value.map((t, j) => ({ label: `${t.title}${t.exited ? ' · ended' : ''}`, keys: j === i ? 'Current' : undefined, run: () => show(j) })),
      { sep: true, label: '' },
      { label: 'Rename…', keys: 'F2', run: () => startRename(i) },
      { label: 'Clear', run: () => tabs.value[i]?.term.clear() },
      { label: 'Kill', disabled: !!tabs.value[i]?.exited, run: () => kill(i) },
      { label: 'Close', run: () => close(i) },
    ],
  }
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
    <Teleport defer to="#ke-ptools">
      <template v-if="active">
        <input
          v-if="renaming" v-model="renaming.value" v-select class="kt-ren" aria-label="Terminal name" spellcheck="false"
          @keydown.enter.prevent="endRename(true)" @keydown.esc.prevent.stop="endRename(false)" @blur="endRename(true)"
        />
        <button
          v-else-if="tabs[current]" type="button" class="kt-pick" aria-haspopup="menu" :aria-label="`Terminal: ${tabs[current].title}. Choose a terminal`"
          :title="`${tabs[current].title}. F2 to rename`" @click="listMenu" @keydown.f2.prevent="startRename(current)"
        ><UiIcon name="terminal" /><span class="kt-t">{{ tabs[current].title }}<template v-if="tabs[current].exited"> · ended</template></span><UiIcon name="chevron" class="kt-ch" /></button>
        <button type="button" class="ke-ib" aria-label="New terminal" title="New terminal (Ctrl Shift `)" @click="add()"><UiIcon name="plus" /></button>
        <button v-if="tabs.length" type="button" class="ke-ib kt-wide" aria-label="Kill this terminal" title="Kill the running shell" :disabled="tabs[current]?.exited" @click="kill(current)"><UiIcon name="stop" /></button>
        <button v-if="tabs.length" type="button" class="ke-ib kt-wide" aria-label="Close this terminal" title="Close this terminal" @click="close(current)"><UiIcon name="trash" /></button>
      </template>
    </Teleport>
    <div ref="host" class="kt-host"></div>
    <ContextMenu v-if="menu" :items="menu.items" :x="menu.x" :y="menu.y" label="Terminal" @close="menu = null" />
  </section>
</template>

<style scoped>
.kt { height: 100%; display: flex; flex-direction: column; background: var(--bg); }
.kt-pick { min-width: 0; height: 24px; display: inline-flex; align-items: center; gap: 6px; margin-right: 4px; padding: 0 6px 0 8px; border: 1px solid var(--border-strong); border-radius: 6px; background: var(--bg); color: var(--text); font: 12px var(--font-sans); cursor: pointer; }
.kt-pick:hover { background: var(--surface2); }
.kt-pick:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.kt-t { min-width: 0; max-width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.kt-ch { transform: rotate(90deg); color: var(--muted); }
@container ke-prow (max-width: 440px) {
  .kt-pick { padding: 0 4px; }
  .kt-pick .ui-icon:first-child, .kt-t, .ke-ib.kt-wide { display: none; }
}
.kt-ren { width: 180px; min-width: 0; height: 24px; box-sizing: border-box; margin-right: 4px; padding: 0 8px; border: 1px solid var(--accent); border-radius: 6px; background: var(--bg); color: var(--text); font: 12px var(--font-sans); outline: none; }
.kt-host { flex: 1; min-height: 0; padding: 4px 0 0 14px; }
.kt-host :deep(.kt-term) { height: 100%; }
</style>
