<script setup lang="ts">
// N-D5: app gagal boot atau perintah artisan gagal. Pesan menunjuk ke file
// dan baris penyebab bila ada, dan ke Laravel log project.
import UiBanner from '@/components/ui/UiBanner.vue'
import UiButton from '@/components/ui/UiButton.vue'
import { openEditor } from '@/editor/api'
import { useToast } from '@/composables/useToast'
import type { Failure } from '@/utils/laravelTools'

const props = defineProps<{ failure: Failure; folder: string; busy?: boolean }>()
const emit = defineEmits<{ retry: []; laravelLog: [] }>()
const toast = useToast()

const sep = /\\/.test(props.folder) ? '\\' : '/'

async function openCause(): Promise<void> {
  const f = props.failure
  if (!f.file) return
  try {
    await openEditor(props.folder, `${props.folder.replace(/[\\/]$/, '')}${sep}${f.file.split('/').join(sep)}`, f.line)
  } catch (e) {
    toast.error(`Could not open ${f.file}: ${String(e)}`)
  }
}
</script>

<template>
  <UiBanner tone="err" :title="`${failure.command.split(' ').slice(0, 3).join(' ')} failed${failure.exitCode != null ? ` with exit code ${failure.exitCode}` : ''}`">
    <p class="af-msg">{{ failure.message }}</p>
    <p v-if="failure.file" class="af-dim">
      <code>{{ failure.file }}<template v-if="failure.line"> line {{ failure.line }}</template></code> is where it stopped. The app has to boot before Kova can read this.
    </p>
    <p v-else class="af-dim">The app has to boot before Kova can read this. The Laravel log usually has the full error.</p>
    <div class="af-row">
      <UiButton v-if="failure.file" variant="accent" @click="openCause">Open {{ failure.file }}<template v-if="failure.line">:{{ failure.line }}</template></UiButton>
      <UiButton @click="emit('laravelLog')">Laravel log</UiButton>
      <UiButton variant="quiet" :loading="busy" @click="emit('retry')">Try again</UiButton>
    </div>
  </UiBanner>
</template>

<style scoped>
.af-msg { margin: 0; font-family: var(--font-mono); font-size: var(--text-xs); overflow-wrap: anywhere; }
.af-dim { margin: 4px 0 0; font-size: var(--text-xs); color: var(--muted); }
.af-dim code { font-family: var(--font-mono); }
.af-row { display: flex; gap: var(--space-2); flex-wrap: wrap; margin-top: var(--space-2); }
</style>
