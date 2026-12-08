<script setup lang="ts">
// Baris atas Kova Editor (KE1 K1): menu bar, command center (membuka Quick
// Open), dan chip dev server project dalam tiga keadaan: berjalan (:port),
// Starting, atau Start <nama>. Jendela tetap memakai bingkai native Windows,
// jadi tombol minimize/maximize/close ada di bingkai, bukan di sini.
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import MenuBar from './MenuBar.vue'
import ContextMenu, { type MenuItem } from './ContextMenu.vue'
import type { ShellCmd } from './menus'
import { chord } from './keys'
import { dev, disposeDevServer, initDevServer, isRunning, openDev, restartDev, startDev, stopDev } from './devServer'

const props = defineProps<{ commands: ShellCmd[]; root: string; rootName: string }>()
const emit = defineEmits<{ quick: [prefix: string]; toast: [text: string] }>()

watch(() => props.root, (r) => { if (r) void initDevServer(r) }, { immediate: true })

const chip = ref<HTMLButtonElement | null>(null)
const menu = ref<{ x: number; y: number; items: MenuItem[] } | null>(null)

type ChipState = 'running' | 'slow' | 'starting' | 'stopped'
const chipState = computed<ChipState>(() => {
  if (dev.state === 'running') return 'running'
  if (dev.state === 'unresponsive') return 'slow'
  if (dev.state === 'starting' || dev.busy) return 'starting'
  return 'stopped'
})
const chipText = computed(() => {
  const name = dev.project?.name ?? ''
  if (chipState.value === 'running' || chipState.value === 'slow') return `${name} :${dev.port ?? ''}`
  if (chipState.value === 'starting') return `Starting ${name}…`
  return `Start ${name}`
})
const chipLabel = computed(() => {
  const name = dev.project?.name ?? ''
  if (chipState.value === 'running') return `Dev server ${name} running on port ${dev.port}. Open actions`
  if (chipState.value === 'slow') return `Dev server ${name} is not answering on port ${dev.port}. Open actions`
  if (chipState.value === 'starting') return `Dev server ${name} is starting. Open actions`
  return `Start dev server ${name}`
})

async function attempt(fn: () => Promise<void>): Promise<void> {
  try {
    await fn()
  } catch (e) {
    emit('toast', e instanceof Error ? e.message : String(e))
  }
}
function chipClick(): void {
  if (chipState.value === 'stopped') {
    void attempt(startDev)
    return
  }
  const box = chip.value?.getBoundingClientRect()
  const live = isRunning(dev.state)
  menu.value = {
    x: box ? box.right - 220 : 200, y: box ? box.bottom + 4 : 40,
    items: [
      { label: 'Open in Browser', disabled: !live, run: () => attempt(openDev) },
      { label: 'Restart', keys: 'Ctrl Alt R', run: () => attempt(restartDev) },
      { label: 'Stop', run: () => attempt(stopDev) },
    ],
  }
}
function closeMenu(): void {
  menu.value = null
  chip.value?.focus()
}

// Ctrl Alt R: restart dev server (atau start bila berhenti), dari mana saja.
function onKey(e: KeyboardEvent): void {
  if (chord(e) !== 'Ctrl+Alt+R') return
  const c = props.commands.find((x) => x.label === 'Kova: Restart Dev Server')
  if (!c) return
  e.preventDefault()
  void c.run()
}
onMounted(() => window.addEventListener('keydown', onKey))
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
  disposeDevServer()
})
</script>

<template>
  <header class="ktb">
    <svg class="ktb-logo" viewBox="0 0 20 20" width="18" height="18" aria-hidden="true">
      <rect width="20" height="20" rx="5" fill="#262a32" />
      <path d="M7 4.5v11M7 10.5l6-6" stroke="#e9eaee" stroke-width="2" stroke-linecap="round" fill="none" />
      <path d="M9.2 8.5L13.5 15.5" stroke="#6fc3ea" stroke-width="2" stroke-linecap="round" fill="none" />
    </svg>
    <MenuBar :commands="commands" @quick="(p) => emit('quick', p)" />
    <div class="ktb-center">
      <button type="button" class="ktb-cc" :aria-label="`Search files in ${rootName} (Ctrl P)`" title="Go to file (Ctrl P). Type > for commands." @click="emit('quick', '')">
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><circle cx="7" cy="7" r="4" /><path d="M10 10l3.5 3.5" /></svg>
        <span class="nm">{{ rootName }}</span><span class="ph">· Search files</span>
        <span class="sp"></span>
        <kbd>Ctrl P</kbd>
      </button>
    </div>
    <button
      v-if="dev.project" ref="chip" type="button" class="ktb-run" :class="chipState" :aria-label="chipLabel" :title="chipLabel"
      :aria-haspopup="chipState === 'stopped' ? undefined : 'menu'" :disabled="dev.busy && chipState === 'stopped'" @click="chipClick"
    >
      <span class="dot" aria-hidden="true"></span>{{ chipText }}
    </button>
    <ContextMenu v-if="menu" :items="menu.items" :x="menu.x" :y="menu.y" label="Dev server" @close="closeMenu" />
  </header>
</template>

<style scoped>
.ktb { grid-column: 1 / 4; grid-row: 1; display: flex; align-items: center; gap: 8px; padding: 0 10px; min-width: 0; border-bottom: 1px solid var(--border); background: var(--surface); }
.ktb-logo { flex: none; }
.ktb-center { flex: 1; min-width: 0; display: flex; justify-content: center; }
.ktb-cc { width: min(400px, 100%); height: 24px; display: flex; align-items: center; gap: 8px; padding: 0 6px 0 10px; border-radius: 6px; border: 1px solid var(--border-strong); background: var(--bg); color: var(--muted); font: 12px var(--font-sans); cursor: pointer; overflow: hidden; white-space: nowrap; }
.ktb-cc:hover { border-color: rgba(111, 195, 234, .45); color: var(--text); }
.ktb-cc:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.ktb-cc .nm { color: var(--text); overflow: hidden; text-overflow: ellipsis; }
.ktb-cc .ph { color: var(--faint); }
.ktb-cc .sp { flex: 1; }
.ktb-cc kbd { font: 11px var(--font-sans); padding: 1px 5px; border-radius: 4px; border: 1px solid var(--border-strong); color: var(--muted); }
.ktb-run { flex: none; height: 24px; display: inline-flex; align-items: center; gap: 6px; padding: 0 9px; border-radius: 6px; border: 1px solid var(--border-strong); background: var(--surface2); color: var(--text); font: 12px var(--font-sans); cursor: pointer; white-space: nowrap; }
.ktb-run:hover:not(:disabled) { background: var(--surface3); }
.ktb-run:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
.ktb-run:disabled { opacity: .6; cursor: default; }
.ktb-run .dot { width: 7px; height: 7px; border-radius: 50%; background: var(--faint); }
.ktb-run.running { color: var(--green); border-color: rgba(127, 214, 164, .35); background: rgba(127, 214, 164, .08); }
.ktb-run.running .dot { background: var(--green); }
.ktb-run.slow { color: var(--amber); border-color: rgba(232, 201, 138, .35); }
.ktb-run.slow .dot { background: var(--amber); }
.ktb-run.starting .dot { background: var(--amber); animation: ktb-pulse 1.2s ease-in-out infinite; }
.ktb-run.stopped .dot { background: none; border: 1.5px solid var(--muted); width: 6px; height: 6px; }
@keyframes ktb-pulse { 50% { opacity: .35; } }
@media (prefers-reduced-motion: reduce) { .ktb-run.starting .dot { animation: none; } }
@media (max-width: 760px) { .ktb-cc .ph, .ktb-cc kbd { display: none; } }
</style>
