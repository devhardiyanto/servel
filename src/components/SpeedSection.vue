<script setup lang="ts">
// Dev server PHP lebih cepat (fitur A): OPcache, realpath cache, dan worker
// server bawaan (Linux/macOS) untuk dev server project ini saja.
import { computed, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import UiToggle from '@/components/ui/UiToggle.vue'
import { useConfig } from '@/composables/useConfig'
import type { Project } from '@/types/mise'

const props = defineProps<{ project: Project; running: boolean }>()
const { updateProject } = useConfig()

interface SpeedStatus {
  php: boolean
  unsupported: string | null
  on: boolean
  phpVersion: string | null
  opcache: 'loaded' | 'file' | 'missing'
  workers: number | null
  error: string | null
}

const status = ref<SpeedStatus | null>(null)
const error = ref('')
const changedWhileRunning = ref(false)
const on = computed(() => props.project.fastPhp !== false)

async function load(): Promise<void> {
  try {
    status.value = await invoke<SpeedStatus>('speed_status', { projectId: props.project.id })
    error.value = ''
  } catch (e) {
    status.value = null
    error.value = String(e)
  }
}
watch(() => [props.project.id, props.project.path, props.project.wsl, props.project.runMode], () => {
  changedWhileRunning.value = false
  void load()
}, { immediate: true })
watch(() => props.running, (r) => { if (!r) changedWhileRunning.value = false })

async function toggle(): Promise<void> {
  error.value = ''
  try {
    await updateProject(props.project.id, { fastPhp: on.value ? false : null })
    changedWhileRunning.value = props.running
  } catch (e) {
    error.value = `Could not save: ${String(e)}`
  }
}

const opcacheText = computed(() => {
  const s = status.value
  if (!s) return ''
  if (s.opcache === 'loaded') return `OPcache is loaded by php.ini (PHP ${s.phpVersion}); Kova tunes it for development.`
  if (s.opcache === 'file') return `Kova loads OPcache for this dev server (PHP ${s.phpVersion}); php.ini does not change.`
  return `OPcache is not available for PHP ${s.phpVersion ?? ''}; only the other settings apply.`
})
</script>

<template>
  <section v-if="status?.php" class="spd" aria-labelledby="spd-title">
    <h3 id="spd-title" class="spd-label">Performance</h3>
    <p v-if="status.unsupported" class="spd-dim">{{ status.unsupported }}</p>
    <template v-else>
      <div class="spd-row">
        <UiToggle size="sm" label="Faster PHP dev server" :on="on" @click="toggle" />
        <span>Faster PHP dev server</span>
        <span v-if="changedWhileRunning" class="spd-hint">Restart {{ project.name }} to apply.</span>
      </div>
      <ul v-if="on" class="spd-list">
        <li>{{ opcacheText }} File changes show up on the next request.</li>
        <li>Larger realpath cache, so PHP checks the disk less often.</li>
        <li v-if="status.workers">The built-in server handles {{ status.workers }} requests at once (<code>PHP_CLI_SERVER_WORKERS</code>), so assets and API calls do not wait in line.</li>
        <li v-else>Parallel requests are not available: PHP's built-in server handles one request at a time on Windows.</li>
      </ul>
      <p v-else class="spd-dim">The dev server runs with PHP's own settings.</p>
    </template>
    <p v-if="error || status?.error" class="spd-err">{{ error || status?.error }}</p>
  </section>
</template>

<style scoped>
.spd { display: flex; flex-direction: column; gap: var(--space-2); }
.spd-label { margin: 0; font-size: var(--text-xs); font-weight: 500; color: var(--muted); }
.spd-row { display: flex; gap: var(--space-2); align-items: center; flex-wrap: wrap; font-size: var(--text-sm); }
.spd-hint { color: var(--amber); font-size: var(--text-xs); }
.spd-dim { margin: 0; color: var(--faint); font-size: var(--text-xs); }
.spd-err { margin: 0; color: var(--red); font-size: var(--text-xs); }
.spd-list { margin: 0; padding-left: 18px; display: flex; flex-direction: column; gap: 2px; color: var(--faint); font-size: var(--text-xs); }
.spd-list code { font-family: var(--font-mono); font-size: var(--text-xs); }
</style>
