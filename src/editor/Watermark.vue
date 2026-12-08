<script setup lang="ts">
// Tampilan kosong editor (KE1 K7): tanda Kova redup dan pintasan yang bisa
// diklik. Dua pintasan khas Kova (dev server, Tinker) hanya tampil bila
// perintahnya ada: dev server butuh project Kova, Tinker datang dari K6.
import { computed } from 'vue'
import type { ShellCmd } from './menus'
import { dev } from './devServer'

const props = defineProps<{ commands: ShellCmd[]; title: string }>()
const emit = defineEmits<{ quick: [prefix: string] }>()

interface Item { label: string; keys?: string; run: () => void }
const find = (re: RegExp) => props.commands.find((c) => re.test(c.label))
const items = computed<Item[]>(() => {
  const out: Item[] = [
    { label: 'Show all commands', keys: 'Ctrl Shift P', run: () => emit('quick', '>') },
    { label: 'Go to file', keys: 'Ctrl P', run: () => emit('quick', '') },
  ]
  const add = (label: string, c: ShellCmd | undefined, keys?: string) => {
    if (c) out.push({ label, keys: keys ?? c.keys, run: () => void c.run() })
  }
  add('Find in files', find(/^Search: Find in Files$/))
  add('Toggle terminal', find(/^View: Toggle Terminal$/))
  if (dev.project) add('Restart dev server', find(/^Kova: Restart Dev Server$/))
  add('New Tinker scratch', find(/tinker/i))
  return out
})
</script>

<template>
  <div class="kwm">
    <svg class="kwm-logo" viewBox="0 0 20 20" width="72" height="72" aria-hidden="true">
      <rect width="20" height="20" rx="5" fill="#262a32" />
      <path d="M7 4.5v11M7 10.5l6-6" stroke="#e9eaee" stroke-width="2" stroke-linecap="round" fill="none" />
      <path d="M9.2 8.5L13.5 15.5" stroke="#6fc3ea" stroke-width="2" stroke-linecap="round" fill="none" />
    </svg>
    <p class="kwm-t">{{ title }}</p>
    <ul class="kwm-l" aria-label="Shortcuts">
      <li v-for="it in items" :key="it.label">
        <button type="button" class="kwm-b" @click="it.run()">
          <span>{{ it.label }}</span><kbd v-if="it.keys">{{ it.keys }}</kbd>
        </button>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.kwm { flex: 1; min-height: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 18px; padding: 16px; overflow: auto; }
.kwm-logo { opacity: .35; flex: none; }
.kwm-t { margin: 0; color: var(--muted); font-size: 13px; }
.kwm-l { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; min-width: min(320px, 100%); }
.kwm-b { width: 100%; display: flex; align-items: center; justify-content: space-between; gap: 24px; height: 28px; padding: 0 10px; border: 0; border-radius: 6px; background: none; color: var(--muted); font: 13px var(--font-sans); cursor: pointer; }
.kwm-b:hover { background: var(--surface2); color: var(--text); }
.kwm-b:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; color: var(--text); }
.kwm-b kbd { font: 11px var(--font-sans); padding: 1px 6px; border-radius: 4px; border: 1px solid var(--border-strong); color: var(--muted); }
</style>
