<script setup lang="ts">
// Menu bar Kova Editor (KE1 K1): File, Edit, Selection, View, Go, Terminal,
// Help. Isinya perintah palet (lihat menus.ts). Keyboard seperti VS Code:
// Alt (ditekan sendiri) atau F10 memfokuskan menu bar, Alt+huruf membuka
// menunya, panah kiri/kanan pindah menu, atas/bawah pindah item, Esc kembali.
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { MENUS as EDITOR_MENUS, resolveMenu, menuForKey, type MenuDef, type MenuEntry, type ShellCmd } from './menus'

// `menus`: jendela lain (Kova Database) memakai menu bar ini dengan isinya sendiri.
const props = defineProps<{ commands: ShellCmd[]; menus?: MenuDef[] }>()
const emit = defineEmits<{ quick: [prefix: string] }>()

const root = ref<HTMLElement | null>(null)
const open = ref(-1)
const focusIdx = ref(0)
/** Garis bawah huruf Alt+huruf, tampil saat Alt ditekan atau menu bar fokus dari keyboard. */
const hint = ref(false)
let returnTo: HTMLElement | null = null
let altAlone = false

const menuList = computed(() => props.menus ?? EDITOR_MENUS)
const entries = computed<MenuEntry[]>(() => (open.value >= 0 ? resolveMenu(menuList.value[open.value], props.commands) : []))

function barButtons(): HTMLButtonElement[] {
  return Array.from(root.value?.querySelectorAll<HTMLButtonElement>('.kmb-top') ?? [])
}
function items(): HTMLButtonElement[] {
  return Array.from(root.value?.querySelectorAll<HTMLButtonElement>('.kmb-item') ?? [])
}
function inBar(): boolean {
  return !!root.value?.contains(document.activeElement)
}
/** Simpan elemen yang fokus sebelum masuk menu bar (dikembalikan saat keluar). */
function remember(): void {
  if (!inBar()) returnTo = document.activeElement instanceof HTMLElement ? document.activeElement : null
}
function focusBar(i: number): void {
  remember()
  focusIdx.value = (i + menuList.value.length) % menuList.value.length
  void nextTick(() => barButtons()[focusIdx.value]?.focus())
}
async function openMenu(i: number, focus: 'first' | 'last' | 'none' = 'first'): Promise<void> {
  remember()
  focusIdx.value = (i + menuList.value.length) % menuList.value.length
  open.value = focusIdx.value
  await nextTick()
  const list = items()
  if (focus === 'first') list[0]?.focus()
  else if (focus === 'last') list[list.length - 1]?.focus()
  else barButtons()[focusIdx.value]?.focus()
}
/** Tutup semua dan kembalikan fokus ke tempat semula (editor, tree). */
function leave(): void {
  open.value = -1
  hint.value = false
  const t = returnTo
  returnTo = null
  if (t && t.isConnected) t.focus()
  else (document.activeElement as HTMLElement | null)?.blur()
}
function closeToBar(): void {
  open.value = -1
  void nextTick(() => barButtons()[focusIdx.value]?.focus())
}

function run(e: MenuEntry): void {
  leave()
  void nextTick(() => {
    if (e.quick !== undefined) emit('quick', e.quick)
    else void e.run?.()
  })
}

function barKey(e: KeyboardEvent, i: number): void {
  let handled = true
  if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
    const j = i + (e.key === 'ArrowRight' ? 1 : -1)
    if (open.value >= 0) void openMenu(j)
    else focusBar(j)
  }
  else if (e.key === 'Home') focusBar(0)
  else if (e.key === 'End') focusBar(menuList.value.length - 1)
  else if (e.key === 'ArrowDown' || e.key === 'Enter' || e.key === ' ') void openMenu(i, 'first')
  else if (e.key === 'ArrowUp') void openMenu(i, 'last')
  else if (e.key === 'Escape') leave()
  else if (e.key === 'Tab') { open.value = -1; hint.value = false; handled = false }
  else handled = false
  if (handled) { e.preventDefault(); e.stopPropagation() }
}
function menuKey(e: KeyboardEvent): void {
  const list = items()
  const at = list.indexOf(document.activeElement as HTMLButtonElement)
  let handled = true
  if (e.key === 'ArrowDown') list[(at + 1) % list.length]?.focus()
  else if (e.key === 'ArrowUp') list[(at - 1 + list.length) % list.length]?.focus()
  else if (e.key === 'Home') list[0]?.focus()
  else if (e.key === 'End') list[list.length - 1]?.focus()
  else if (e.key === 'ArrowRight') void openMenu(open.value + 1)
  else if (e.key === 'ArrowLeft') void openMenu(open.value - 1)
  else if (e.key === 'Escape') closeToBar()
  else if (e.key === 'Tab') leave()
  else handled = false
  if (handled) { e.preventDefault(); e.stopPropagation() }
}
function topClick(i: number): void {
  if (open.value === i) closeToBar()
  else void openMenu(i, 'none')
}
function topHover(i: number): void {
  if (open.value >= 0 && open.value !== i) void openMenu(i, 'none')
}

/** Ada dialog modal: menu bar tidak menangkap tombol. */
const modal = () => !!document.querySelector('.ke-scrim')

function onKeyDown(e: KeyboardEvent): void {
  if (e.key === 'Alt') {
    altAlone = !e.ctrlKey && !e.shiftKey && !e.metaKey
    hint.value = altAlone
    return
  }
  altAlone = false
  if (modal()) return
  if (e.key === 'F10' && !e.altKey && !e.ctrlKey && !e.shiftKey) {
    e.preventDefault()
    if (inBar()) leave()
    else { hint.value = true; focusBar(0) }
    return
  }
  if (e.altKey && !e.ctrlKey && !e.shiftKey && !e.metaKey && e.key.length === 1) {
    const m = menuForKey(e.key, menuList.value)
    if (m) {
      e.preventDefault()
      hint.value = true
      void openMenu(menuList.value.indexOf(m), 'first')
    }
  }
}
function onKeyUp(e: KeyboardEvent): void {
  if (e.key !== 'Alt') return
  const alone = altAlone
  altAlone = false
  if (!alone || modal()) { if (!inBar()) hint.value = false; return }
  // Alt sendiri: masuk atau keluar menu bar (tanpa membuka menu).
  e.preventDefault()
  if (inBar()) leave()
  else { hint.value = true; focusBar(0) }
}
function onMouseDown(e: MouseEvent): void {
  if (open.value >= 0 && !root.value?.contains(e.target as Node)) {
    open.value = -1
    hint.value = false
  }
}
function onFocusOut(e: FocusEvent): void {
  if (!root.value?.contains(e.relatedTarget as Node | null) && e.relatedTarget) {
    open.value = -1
    hint.value = false
  }
}
onMounted(() => {
  window.addEventListener('keydown', onKeyDown)
  window.addEventListener('keyup', onKeyUp)
  window.addEventListener('mousedown', onMouseDown, true)
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeyDown)
  window.removeEventListener('keyup', onKeyUp)
  window.removeEventListener('mousedown', onMouseDown, true)
})
</script>

<template>
  <div ref="root" class="kmb" role="menubar" aria-label="Menu bar" @focusout="onFocusOut">
    <div v-for="(m, i) in menuList" :key="m.id" class="kmb-w">
      <button
        type="button" class="kmb-top" role="menuitem" aria-haspopup="menu" :aria-expanded="open === i" :class="{ on: open === i }"
        :tabindex="i === focusIdx ? 0 : -1" :aria-keyshortcuts="`Alt+${m.mnemonic.toUpperCase()}`"
        @click="topClick(i)" @mouseenter="topHover(i)" @keydown="barKey($event, i)"
      ><span :class="{ mn: hint }">{{ m.label[0] }}</span>{{ m.label.slice(1) }}</button>
      <div v-if="open === i" class="kmb-dd" role="menu" :aria-label="m.label" @keydown="menuKey">
        <template v-for="(it, k) in entries" :key="k">
          <div v-if="it.sep" class="kmb-sep" role="separator"></div>
          <button v-else type="button" role="menuitem" class="kmb-item" tabindex="-1" @click="run(it)">
            <span>{{ it.label }}</span><span v-if="it.keys" class="kmb-k">{{ it.keys }}</span>
          </button>
        </template>
      </div>
    </div>
  </div>
</template>

<style scoped>
.kmb { display: flex; gap: 1px; }
.kmb-w { position: relative; }
.kmb-top { height: 24px; padding: 0 7px; border: 0; border-radius: 6px; background: none; color: var(--muted); font: 12px var(--font-sans); cursor: pointer; }
.kmb-top:hover, .kmb-top.on { background: var(--surface2); color: var(--text); }
.kmb-top:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; color: var(--text); }
.mn { text-decoration: underline; text-underline-offset: 2px; }
.kmb-dd { position: absolute; left: 0; top: 28px; z-index: 75; min-width: 240px; padding: 4px; background: var(--surface2); border: 1px solid var(--border-strong); border-radius: 8px; box-shadow: var(--shadow-md); }
.kmb-item { display: flex; align-items: center; gap: 24px; width: 100%; height: 26px; padding: 0 10px; border: 0; border-radius: 4px; background: none; color: var(--text); font: 13px var(--font-sans); text-align: left; cursor: pointer; white-space: nowrap; }
.kmb-item:hover, .kmb-item:focus-visible { background: var(--surface3); outline: none; }
.kmb-item:focus-visible { box-shadow: inset 0 0 0 1px var(--accent); }
.kmb-k { margin-left: auto; color: var(--muted); font-size: 12px; }
.kmb-sep { height: 1px; margin: 4px 6px; background: var(--border); }
</style>
