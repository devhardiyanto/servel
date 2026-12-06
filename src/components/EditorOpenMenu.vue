<script setup lang="ts">
// Menu Open… di header Projects (canvas S1): Open folder, Open .code-workspace,
// dan Recent seperti di VS Code. Folder yang bukan project Kova boleh dibuka;
// Kova tidak menambahkannya diam-diam.
import { computed, onMounted } from 'vue'
import UiMenu, { type MenuItem } from '@/components/ui/UiMenu.vue'
import { useEditorEntry } from '@/composables/useEditorEntry'

const entry = useEditorEntry()
onMounted(() => void entry.refresh())

const items = computed<MenuItem[]>(() => {
  const out: MenuItem[] = [
    { id: 'folder', label: 'Open folder…', hint: 'Ctrl O' },
    { id: 'workspace', label: 'Open .code-workspace…' },
  ]
  entry.recent.value.slice(0, 8).forEach((r, i) => {
    out.push({
      id: `recent:${r.key}`,
      label: r.name,
      hint: !r.exists ? 'not found' : r.workspace ? 'workspace' : r.inKova ? 'folder' : 'not in Kova',
      separator: i === 0,
    })
  })
  return out
})

async function onSelect(id: string): Promise<void> {
  if (id === 'folder') await entry.openFolder()
  else if (id === 'workspace') await entry.openCodeWorkspace()
  else if (id.startsWith('recent:')) {
    const r = entry.recent.value.find((x) => x.key === id.slice(7))
    if (r) await entry.openRecent(r)
  }
}
</script>

<template>
  <span @pointerenter="entry.refresh()" @focusin="entry.refresh()">
    <UiMenu :items="items" label="Open in Kova Editor" trigger-text="Open…" @select="onSelect" />
  </span>
</template>
