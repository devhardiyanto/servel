<script setup lang="ts">
// Cadangan gagal ditulis saat jendela ditutup: menutup begitu saja menghilangkan perubahan.
// `stale`: cadangan usang gagal dihapus, dan isinya akan kembali saat folder dibuka lagi.
import type { EditorClose } from './useEditorClose'

const props = defineProps<{ state: EditorClose }>()
const { problem, choose } = props.state
const vFocus = { mounted: (el: HTMLElement) => el.focus() }
</script>

<template>
  <div v-if="problem" class="ke-scrim">
    <div class="ke-modal ke-cp" role="alertdialog" aria-modal="true" aria-labelledby="ke-cp-t" @keydown.esc="choose('cancel')">
      <h2 id="ke-cp-t">{{ problem.stale ? "Old backups couldn't be removed" : "Unsaved changes couldn't be backed up" }}</h2>
      <p>{{ problem.reason }}</p>
      <p v-if="problem.stale">These changes were already saved or undone, but Kova may restore them the next time you open the folder:</p>
      <p v-else>Closing now loses the changes in {{ problem.files.length === 1 ? 'this file' : `these ${problem.files.length} files` }}:</p>
      <ul><li v-for="f in problem.files" :key="f">{{ f }}</li></ul>
      <div class="acts">
        <button type="button" class="ke-btn" :class="{ danger: !problem.stale }" @click="choose('discard')">{{ problem.stale ? 'Close anyway' : 'Close and lose changes' }}</button>
        <span class="sp"></span>
        <button type="button" class="ke-btn" @click="choose('cancel')">Keep open</button>
        <button v-if="problem.stale" v-focus type="button" class="ke-btn pri" @click="choose('retry')">Try again</button>
        <button v-else type="button" class="ke-btn" @click="choose('retry')">Try again</button>
        <button v-if="!problem.stale" v-focus type="button" class="ke-btn pri" @click="choose('save')">Save all</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ke-modal.ke-cp { width: min(520px, calc(100% - 32px)); }
.ke-cp p + p { margin-top: 8px; }
.ke-cp ul { margin: 6px 0 0; padding: 0; list-style: none; max-height: 24vh; overflow: auto; font: 12px/1.7 var(--font-mono); overflow-wrap: anywhere; }
.ke-cp .acts { flex-wrap: wrap; }
.ke-cp .sp { flex: 1; }
</style>
