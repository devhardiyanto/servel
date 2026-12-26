<script setup lang="ts">
// Panel kanan Runtimes untuk selain PHP di PC ini: di mana versi ini terpasang
// dan versi mana yang dipakai project.
import UiButton from '@/components/ui/UiButton.vue'

defineProps<{
  tool: string
  label: string
  /** '' = PC ini, selain itu nama distro WSL. */
  loc: string
  globalVersion: string
  installed: number
  mise: string | null
  hasWsl: boolean
}>()
const emit = defineEmits<{ openIni: []; copyIni: [] }>()
</script>

<template>
  <!-- Canvas L8: php.ini di distro belum diatur Kova; jelaskan, jangan tampilkan milik Windows. -->
  <aside v-if="tool === 'php' && loc" class="rtt-wslext" aria-labelledby="rtt-wslext-h">
    <h2 id="rtt-wslext-h" class="rtt-wslext__h">PHP extensions in {{ loc }}</h2>
    <p>
      Kova manages extensions only for PHP on Windows. The PHP versions in {{ loc }} keep their own php.ini,
      and Kova does not change it.
    </p>
    <p>
      To turn an extension on there, run <code>php --ini</code> in {{ loc }} to see which php.ini that PHP reads,
      edit it, then restart the project.
    </p>
    <div class="rtt-wslext__btns">
      <UiButton @click="emit('openIni')">Open php.ini folder</UiButton>
      <UiButton variant="quiet" @click="emit('copyIni')">Copy php --ini</UiButton>
    </div>
  </aside>
  <aside v-else class="rtt-wslext" aria-labelledby="rtt-where-h">
    <h2 id="rtt-where-h" class="rtt-wslext__h">{{ label }} {{ loc ? `in ${loc}` : 'on this PC' }}</h2>
    <p>mise installs these versions{{ loc ? ' inside the distro' : '' }}. A project uses the version in its mise.toml, or the global version when it has none.</p>
    <p v-if="!loc && hasWsl">Projects that run inside WSL use the versions of their distro instead.</p>
    <dl class="rtt-kv">
      <dt>Global</dt><dd class="rtt-mono">{{ globalVersion || 'not set' }}</dd>
      <dt>Installed</dt><dd class="rtt-mono">{{ installed }}</dd>
      <dt>mise</dt><dd class="rtt-mono">{{ mise || 'unknown' }}</dd>
    </dl>
  </aside>
</template>

<style scoped>
.rtt-mono { font-family: var(--font-mono); font-size: var(--text-xs); }
.rtt-wslext { display: flex; flex-direction: column; gap: var(--space-2); font-size: var(--text-sm); color: var(--muted); line-height: 1.55; }
.rtt-wslext p { margin: 0; }
.rtt-wslext code { font-family: var(--font-mono); color: var(--text); }
.rtt-wslext__btns { display: flex; flex-wrap: wrap; gap: var(--space-2); }
.rtt-wslext__h { margin: 0; font-size: var(--text-sm); font-weight: 600; color: var(--text); }
.rtt-kv { display: grid; grid-template-columns: max-content 1fr; gap: var(--space-2) var(--space-4); margin: 0; }
.rtt-kv dt { color: var(--faint); font-size: var(--text-xs); }
.rtt-kv dd { margin: 0; color: var(--text); }
</style>
