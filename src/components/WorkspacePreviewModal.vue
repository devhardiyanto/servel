<script setup lang="ts">
// Pratinjau .code-workspace sebelum dibuka dari Projects (canvas W2): folder
// yang ada, yang tidak ditemukan, dan setting yang tidak diterapkan.
import UiModal from '@/components/ui/UiModal.vue'
import UiButton from '@/components/ui/UiButton.vue'
import AppliedSettingsList from '@/components/AppliedSettingsList.vue'
import { computed } from 'vue'
import { useEditorEntry } from '@/composables/useEditorEntry'

const entry = useEditorEntry()
const p = entry.preview
const err = entry.importError
const usable = computed(() => p.value?.folders.filter((f) => f.exists && !f.unsupported) ?? [])
</script>

<template>
  <UiModal :open="!!p" :title="p ? `Open ${p.name}.code-workspace` : ''" size="sm" @close="p = null">
    <template v-if="p">
      <p class="wp-dim">Kova Editor opens these folders in one window. {{ p.source }} and the folders stay unchanged.</p>
      <ul class="wp-list">
        <li v-for="f in p.folders" :key="f.path" :class="{ 'wp-off': !f.exists || f.unsupported }">
          <b>{{ f.name }}</b>
          <span class="wp-path">{{ f.path }}</span>
          <span v-if="!f.exists" class="wp-why">Folder not found, skipped</span>
          <span v-else-if="f.unsupported" class="wp-why">{{ f.unsupported }}</span>
        </li>
      </ul>
      <p v-if="usable.length === 1" class="wp-dim">One folder: it opens like a folder and no group is made. Settings from the file are still used by the editor.</p>
      <details v-if="p.applied && (p.applied.used.length || p.applied.notUsed.length)" class="wp-applied">
        <summary>Settings from the file: {{ p.applied.used.length }} used · {{ p.applied.notUsed.length }} not used</summary>
        <AppliedSettingsList :applied="p.applied" />
      </details>
      <p v-else-if="p.ignored.length" class="wp-dim">Not applied: {{ p.ignored.join(', ') }}.</p>
    </template>
    <template #footer>
      <UiButton size="md" @click="p = null">Cancel</UiButton>
      <UiButton size="md" variant="accent" :disabled="!usable.length" @click="entry.confirmPreview()">
        Open {{ usable.length }} folder{{ usable.length === 1 ? '' : 's' }}
      </UiButton>
    </template>
  </UiModal>
  <UiModal :open="!!err" title="Import workspace" size="sm" @close="err = null">
    <template v-if="err">
      <p class="wp-path">{{ err.file }}</p>
      <p class="wp-title"><b>The file could not be read</b></p>
      <p class="wp-dim">{{ err.message.replace(/^The file could not be read: /, '') }}</p>
      <pre v-if="err.snippet.length" class="wp-snip" aria-label="Lines around the error"><span v-for="[n, l] in err.snippet" :key="n" :class="{ 'wp-snip-on': n === err.line }"><span class="wp-ln">{{ n }}</span>{{ l }}
</span></pre>
    </template>
    <template #footer>
      <UiButton size="md" @click="err = null">Cancel</UiButton>
      <UiButton v-if="err?.line" size="md" @click="entry.openImportErrorInEditor()">Open in Kova Editor</UiButton>
      <UiButton size="md" variant="accent" @click="err && entry.readWorkspaceFile(err.file)">Try again</UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.wp-dim { margin: 0 0 var(--space-2); color: var(--muted); font-size: var(--text-xs); }
.wp-list { list-style: none; margin: 0 0 var(--space-2); padding: 0; display: flex; flex-direction: column; gap: 6px; font-size: var(--text-sm); }
.wp-list li { display: flex; flex-direction: column; gap: 1px; }
.wp-path { font-family: var(--font-mono); font-size: var(--text-xs); color: var(--muted); word-break: break-all; }
.wp-why { font-size: var(--text-xs); color: var(--amber); }
.wp-off b { color: var(--muted); }
.wp-title { margin: var(--space-2) 0 2px; font-size: var(--text-sm); }
.wp-snip { margin: var(--space-2) 0 0; padding: 6px 0; border: 1px solid var(--border); border-radius: var(--radius-sm); font-family: var(--font-mono); font-size: var(--text-xs); overflow-x: auto; white-space: pre; }
.wp-snip > span { display: block; padding: 0 8px; }
.wp-snip-on { background: color-mix(in srgb, var(--red) 12%, transparent); }
.wp-ln { display: inline-block; min-width: 28px; color: var(--muted); user-select: none; }
.wp-applied { margin: var(--space-2) 0; font-size: var(--text-sm); }
.wp-applied summary { cursor: pointer; margin-bottom: 6px; }
</style>
