<script setup lang="ts">
// Debug satu klik (project PHP): Xdebug hanya untuk dev server project ini.
// .vscode/launch.json dibuat hanya setelah konfirmasi, dan tidak pernah ditimpa.
import { computed, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import UiButton from '@/components/ui/UiButton.vue'
import UiModal from '@/components/ui/UiModal.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import { useConfig } from '@/composables/useConfig'
import { useToast } from '@/composables/useToast'
import type { Project } from '@/types/mise'

const props = defineProps<{ project: Project; running: boolean }>()
const { updateProject } = useConfig()
const toast = useToast()

interface DebugStatus {
  php: boolean
  unsupported: string | null
  on: boolean
  phpVersion: string | null
  xdebug: 'loaded' | 'file' | 'missing'
  xdebugVersion: string | null
  launchJson: 'missing' | 'php' | 'other'
  port: number
  error: string | null
}

const status = ref<DebugStatus | null>(null)
const error = ref('')
const confirmOpen = ref(false)
const creating = ref(false)
const changedWhileRunning = ref(false)
const on = computed(() => !!props.project.debug)

async function load(): Promise<void> {
  try {
    status.value = await invoke<DebugStatus>('debug_status', { projectId: props.project.id })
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
    await updateProject(props.project.id, { debug: !on.value })
    changedWhileRunning.value = props.running
  } catch (e) {
    error.value = `Could not save: ${String(e)}`
  }
}

async function createLaunch(): Promise<void> {
  creating.value = true
  try {
    await invoke<string>('debug_create_launch', { projectId: props.project.id })
    confirmOpen.value = false
    toast.show('Created .vscode/launch.json')
    await load()
  } catch (e) {
    error.value = String(e)
    confirmOpen.value = false
  } finally {
    creating.value = false
  }
}

const xdebugText = computed(() => {
  const s = status.value
  if (!s) return 'Checking PHP…'
  if (s.error) return s.error
  const php = s.phpVersion ? `PHP ${s.phpVersion}` : 'PHP'
  const xd = s.xdebugVersion ? `Xdebug ${s.xdebugVersion}` : 'Xdebug'
  if (s.xdebug === 'loaded') return `${xd} is in php.ini for ${php}. Debug turns on step debugging for this project.`
  if (s.xdebug === 'file') return `Kova loads Xdebug for ${php} in this project only. php.ini does not change.`
  return `Xdebug is not installed for ${php}. Install it in Runtimes › PHP › Extensions.`
})
</script>

<template>
  <section v-if="status?.php" class="dbg">
    <h3 class="dbg-label">Debug</h3>
    <p v-if="status.unsupported" class="dbg-dim">{{ status.unsupported }}</p>
    <template v-else>
      <div class="dbg-row">
        <UiToggle size="sm" label="Debug with Xdebug" :on="on" :disabled="status.xdebug === 'missing' && !on" @click="toggle" />
        <span>Debug with Xdebug on port {{ status.port }}</span>
        <span v-if="changedWhileRunning" class="dbg-hint">Restart {{ project.name }} to apply.</span>
      </div>
      <p class="dbg-dim">{{ xdebugText }}</p>
      <p v-if="on" class="dbg-dim">Xdebug only connects for requests that ask for it: the Xdebug helper browser extension, or <code>?XDEBUG_TRIGGER=1</code> in the URL. Other requests run at normal speed.</p>
      <div v-if="status.launchJson === 'missing'" class="dbg-row">
        <UiButton @click="confirmOpen = true">Create launch.json</UiButton>
        <span class="dbg-dim">For VS Code with the PHP Debug extension.</span>
      </div>
      <p v-else-if="status.launchJson === 'php'" class="dbg-dim">.vscode/launch.json has a PHP configuration. In VS Code, start Listen for Xdebug (F5).</p>
      <p v-else class="dbg-dim">.vscode/launch.json has no PHP configuration. Add one for Xdebug on port {{ status.port }}; Kova does not change the file.</p>
    </template>
    <p v-if="error" class="dbg-err" role="alert">{{ error }}</p>

    <UiModal :open="confirmOpen" title="Create .vscode/launch.json?" size="sm" @close="confirmOpen = false">
      <p class="dbg-text">
        Kova writes <code>.vscode/launch.json</code> in {{ project.name }} with one configuration, Listen for Xdebug on port {{ status.port }}.
        It needs the PHP Debug extension in VS Code. Kova never changes the file after that.
      </p>
      <template #footer>
        <UiButton variant="quiet" size="md" @click="confirmOpen = false">Cancel</UiButton>
        <UiButton variant="primary" size="md" :loading="creating" @click="createLaunch">Create file</UiButton>
      </template>
    </UiModal>
  </section>
</template>

<style scoped>
.dbg { display: flex; flex-direction: column; gap: var(--space-2); }
.dbg-label { margin: 0; font-size: var(--text-xs); font-weight: 500; color: var(--muted); }
.dbg-row { display: flex; gap: var(--space-2); align-items: center; flex-wrap: wrap; font-size: var(--text-sm); }
.dbg-hint { color: var(--amber); font-size: var(--text-xs); }
.dbg-dim { margin: 0; color: var(--faint); font-size: var(--text-xs); }
.dbg-err { margin: 0; color: var(--red); font-size: var(--text-xs); }
.dbg-text { margin: 0; line-height: 1.6; }
.dbg-text code, .dbg-dim code { font-family: var(--font-mono); font-size: var(--text-xs); }
</style>
