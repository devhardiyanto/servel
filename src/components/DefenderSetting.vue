<script setup lang="ts">
// Windows saja (fitur C): kecualikan folder project dari pemindaian
// real-time Windows Defender. Selalu lewat dialog konfirmasi + UAC.
import { computed, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import SettingRow from '@/components/SettingRow.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiModal from '@/components/ui/UiModal.vue'
import { useToast } from '@/composables/useToast'

interface Status { supported: boolean; realtime: boolean | null; pending: string[]; done: string[] }
const status = ref<Status | null>(null)
const open = ref(false)
const picked = ref<string[]>([])
const running = ref(false)
const error = ref('')
const toast = useToast()

async function load(): Promise<void> {
  try {
    status.value = await invoke<Status>('defender_status')
  } catch {
    status.value = null
  }
}
onMounted(load)

const desc = computed(() => {
  const s = status.value
  if (!s) return ''
  if (s.realtime === false) return 'Real-time protection is off or another antivirus is active, so there is nothing to speed up.'
  const done = s.done.length ? ` ${s.done.length} project folder${s.done.length === 1 ? ' is' : 's are'} already excluded through Kova.` : ''
  return `Real-time scanning slows down composer install, npm install, file watchers and dev servers.${done}`
})

function start(): void {
  picked.value = [...(status.value?.pending ?? [])]
  error.value = ''
  open.value = true
}

async function apply(): Promise<void> {
  running.value = true
  error.value = ''
  try {
    const msg = await invoke<string>('defender_exclude', { paths: picked.value })
    open.value = false
    toast.show(msg)
    await load()
  } catch (e) {
    error.value = String(e)
  } finally {
    running.value = false
  }
}
</script>

<template>
  <SettingRow v-if="status?.supported" label="Windows Defender" :desc="desc">
    <UiButton :disabled="!status.pending.length || status.realtime === false" @click="start">
      {{ status.pending.length ? `Exclude ${status.pending.length} project folder${status.pending.length === 1 ? '' : 's'}…` : 'All folders excluded' }}
    </UiButton>
  </SettingRow>
  <UiModal :open="open" title="Exclude project folders from Windows Defender" @close="open = false">
    <p class="dfn-text">Windows Defender stops scanning these folders in real time. Files in them are not checked for malware, so only exclude folders with code you trust. Windows asks for administrator approval next.</p>
    <fieldset class="dfn-list">
      <legend class="dfn-legend">Folders</legend>
      <label v-for="p in status?.pending ?? []" :key="p" class="dfn-item">
        <input v-model="picked" type="checkbox" :value="p" />
        <span class="dfn-path">{{ p }}</span>
      </label>
    </fieldset>
    <p v-if="error" class="dfn-err" role="alert">{{ error }}</p>
    <template #footer>
      <UiButton @click="open = false">Cancel</UiButton>
      <UiButton variant="primary" :loading="running" :disabled="!picked.length" @click="apply">Exclude {{ picked.length }} folder{{ picked.length === 1 ? '' : 's' }}</UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.dfn-text { margin: 0 0 var(--space-3); font-size: var(--text-sm); color: var(--muted); line-height: 1.5; }
.dfn-list { margin: 0; padding: 0; border: 0; display: flex; flex-direction: column; gap: var(--space-2); max-height: 260px; overflow: auto; }
.dfn-legend { padding: 0; margin-bottom: var(--space-2); font-size: var(--text-xs); color: var(--faint); }
.dfn-item { display: flex; gap: var(--space-2); align-items: center; font-size: var(--text-sm); min-width: 0; }
.dfn-item input { flex: none; accent-color: var(--accent); }
.dfn-path { font-family: var(--font-mono); font-size: var(--text-xs); overflow-wrap: anywhere; min-width: 0; }
.dfn-item input:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.dfn-err { margin: var(--space-3) 0 0; color: var(--red); font-size: var(--text-xs); }
</style>
