<script setup lang="ts">
// Tombol kecil di baris Logs: buka path:baris di Kova Editor (MVP 4).
// Tampil hanya bila Kova Editor dinyalakan dan path ada di folder project Kova.
import { computed } from 'vue'
import { useConfig } from '@/composables/useConfig'
import { useToast } from '@/composables/useToast'
import { editorSpike, openEditor, errorText } from './api'
import { findLogLink, projectFor } from './logLinks'

const props = defineProps<{ text: string; src: string }>()
const { config } = useConfig()
const toast = useToast()

const target = computed(() => {
  if (!editorSpike.value) return null
  const link = findLogLink(props.text)
  if (!link) return null
  const projects = (config.value.projects ?? []).filter((p) => p.path && !p.wsl)
  if (link.absolute) {
    const folder = projectFor(link.path, projects.map((p) => p.path))
    return folder ? { folder, file: link.path, line: link.line } : null
  }
  // Path relatif: dihitung dari folder project sumber baris ini.
  const p = projects.find((x) => x.name === props.src)
  if (!p) return null
  const sep = p.path.includes('\\') ? '\\' : '/'
  return { folder: p.path, file: p.path.replace(/[\\/]$/, '') + sep + link.path.replace(/[\\/]/g, sep), line: link.line }
})
const label = computed(() => (target.value ? `Open ${target.value.file.split(/[\\/]/).pop()}:${target.value.line} in Kova Editor` : ''))

async function open(): Promise<void> {
  const t = target.value
  if (!t) return
  try {
    await openEditor(t.folder, t.file, t.line)
  } catch (e) {
    toast.error(`Couldn't open Kova Editor: ${errorText(e)}`)
  }
}
</script>

<template>
  <button v-if="target" type="button" class="lpl" :title="label" :aria-label="label" @click.stop="open">
    <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><path d="M6 3H3v10h10v-3 M9 2h5v5 M14 2L7 9"/></svg>
  </button>
</template>

<style scoped>
.lpl { display: inline-flex; align-items: center; justify-content: center; width: 20px; height: 18px; margin-left: 6px; padding: 0; border: 0; border-radius: 4px; background: none; color: var(--muted); cursor: pointer; vertical-align: middle; }
.lpl:hover { background: var(--surface2); color: var(--text); }
.lpl:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
</style>
