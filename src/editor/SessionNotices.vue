<script setup lang="ts">
// Kartu yang berlaku untuk jendela: language server berhenti dan file dari sesi sebelumnya.
import UiBanner from '@/components/ui/UiBanner.vue'
import type { EditorNotices } from './useEditorNotices'

const props = defineProps<{ notices: EditorNotices }>()
const {
  stopped, restartStopped, showStoppedLog, hideStopped, restored, saveRestored, hideRestored, discarding, discardRestored,
} = props.notices
const vFocus = { mounted: (el: HTMLElement) => el.focus() }
</script>

<template>
  <UiBanner v-if="stopped" class="ke-note" tone="err" :title="stopped.title" dismissible @dismiss="hideStopped">
    {{ stopped.text }}
    <template #actions>
      <button type="button" class="ke-btn" @click="restartStopped">Restart</button>
      <button type="button" class="ke-btn quiet" @click="showStoppedLog">View log</button>
    </template>
  </UiBanner>
  <UiBanner
    v-if="restored.length" class="ke-note" tone="info" dismissible
    :title="restored.length === 1 ? `Unsaved changes to ${restored[0].name} are back from your last session` : `${restored.length} unsaved files are back from your last session`" @dismiss="hideRestored"
  >
    They were kept when the window closed. Nothing is written to your files until you save.
    <template #actions>
      <button type="button" class="ke-btn" @click="saveRestored">{{ restored.length === 1 ? 'Save' : 'Save all' }}</button>
      <button type="button" class="ke-btn quiet" @click="discarding = true">{{ restored.length === 1 ? 'Discard…' : 'Discard all…' }}</button>
    </template>
  </UiBanner>
  <div v-if="discarding" class="ke-scrim">
    <div class="ke-modal" role="alertdialog" aria-modal="true" aria-labelledby="ke-dc-t" @keydown.esc="discarding = false">
      <h2 id="ke-dc-t">Discard unsaved changes in {{ restored.length === 1 ? restored[0].name : `${restored.length} files` }}?</h2>
      <ul v-if="restored.length > 1" class="ke-dl"><li v-for="t in restored" :key="t.path">{{ t.rel }}</li></ul>
      <p>The text goes back to the version on disk. Ctrl Z in a file brings your changes back while its tab is open.</p>
      <div class="acts">
        <button v-focus type="button" class="ke-btn" @click="discarding = false">Cancel</button>
        <button type="button" class="ke-btn danger" @click="discardRestored">Discard changes</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ke-dl { margin: 0 0 10px; padding: 0; list-style: none; max-height: 30vh; overflow: auto; font: 12px/1.7 var(--font-mono); overflow-wrap: anywhere; }
</style>
