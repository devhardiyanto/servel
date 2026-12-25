<script setup lang="ts">
// Services › Change port: port di PC untuk satu service. Di dalam container
// port tidak berubah. Container dibuat ulang saat start berikutnya (definisi
// berubah); volume tetap.
import { computed, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import UiModal from '@/components/ui/UiModal.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiButton from '@/components/ui/UiButton.vue'
import { useConfig } from '@/composables/useConfig'
import { useServices } from '@/composables/useServices'
import type { ServiceDef } from '@/types/service'
import { lastPortChange, type PortChange } from '@/utils/portChange'

const props = defineProps<{ open: boolean; def: ServiceDef; suggestion?: number | null }>()
const emit = defineEmits<{ close: []; changed: [change: PortChange] }>()

const { config, setServicePort } = useConfig()
const services = useServices()

const current = computed(() => {
  const latest = services.definitions.value.find((d) => d.id === props.def.id)
  return Number((latest ?? props.def).ports[0]?.host ?? 0)
})
const inner = computed(() => props.def.ports[0]?.container ?? '')
const overridden = computed(() => config.value.servicePorts?.[props.def.id] != null)
const value = ref('')
const check = ref<{ free: boolean; reason: string } | null>(null)
const saving = ref(false)
const error = ref('')
const saved = ref<{ port: number | null; from: number; input: string } | null>(null)

watch(() => props.open, (o) => {
  if (!o) return
  saved.value = null
  value.value = String(props.suggestion ?? current.value)
  error.value = ''
}, { immediate: true })

watch([value, () => props.open], ([raw, open], _, onCleanup) => {
  if (!open) return
  check.value = null
  const n = Number(raw)
  if (!Number.isInteger(n) || n < 1024 || n > 65535) {
    check.value = { free: false, reason: 'Use a port from 1024 to 65535.' }
    return
  }
  if (n === current.value) return
  let stale = false
  const timer = setTimeout(async () => {
    const result = await invoke<{ free: boolean; reason: string }>('project_port_check', { port: n, taken: [] })
      .catch(() => null)
    if (!stale) check.value = result
  }, 250)
  onCleanup(() => {
    stale = true
    clearTimeout(timer)
  })
}, { immediate: true })

const valid = computed(() => {
  const n = Number(value.value)
  return Number.isInteger(n) && n >= 1024 && n <= 65535 && n !== current.value && check.value?.free !== false
})

/** Contoh baris .env dengan port baru. */
const preview = computed(() => {
  const port = value.value || '…'
  // Nama yang sama dengan Connect; Laravel tidak membaca MYSQL_PORT.
  if (props.def.id === 'minio') return `AWS_ENDPOINT=http://127.0.0.1:${port}`
  const name = { mysql: 'DB', postgres: 'DB', mailpit: 'MAIL' }[props.def.id] ?? props.def.id.toUpperCase().replace(/\W/g, '_')
  return `${name}_PORT=${port}`
})

/** Project yang Environment-nya masih menyebut port lama (canvas I9). */
function projectsUsing(port: number): string[] {
  const re = new RegExp(`(^|[^0-9])${port}([^0-9]|$)`)
  return config.value.projects
    .filter((p) => {
      const maps = [p.env ?? {}, ...(p.envs ?? []).map((e) => e.vars)]
      return maps.some((m) => Object.values(m).some((v) => re.test(v)))
    })
    .map((p) => p.name)
}

async function apply(port: number | null): Promise<void> {
  if (saving.value) return
  saving.value = true
  error.value = ''
  const old = saved.value?.from ?? current.value
  try {
    if (saved.value?.port !== port) {
      await setServicePort(props.def.id, port)
      saved.value = { port, from: old, input: value.value }
    }
    await services.reloadDefinitions()
    services.dismissPortConflicts()
    const now = Number(services.definitions.value.find((d) => d.id === props.def.id)?.ports[0]?.host ?? 0)
    if (!now || (port != null && now !== port)) throw new Error('Could not read the new port.')
    value.value = String(now)
    saved.value.input = value.value
    const result = await services.restart(props.def.id)
    if (result.kind !== 'started') {
      if (result.kind === 'failed') throw new Error(result.error)
      if (result.kind === 'port-conflict') throw new Error(`Port ${now} is in use. Choose another port.`)
      throw new Error('The restart did not run.')
    }
    lastPortChange.value = { serviceId: props.def.id, from: old, to: now, projects: projectsUsing(old) }
    emit('changed', lastPortChange.value)
    emit('close')
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err)
    error.value = saved.value?.port === port
      ? `Port setting saved. Could not restart ${props.def.name}. ${message} Retry or change the port.`
      : `Could not save the port. ${message}`
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <UiModal :open="open" :title="`Change ${def.name} port`" :size="overridden || saved ? 'md' : 'sm'" @close="!saving && emit('close')">
    <p class="spm-text">The port on this PC. Inside the container {{ def.name }} keeps {{ inner }}. Kova recreates the container on start; its data volume stays.</p>
    <UiInput
      v-model="value"
      label="Port on this PC"
      :disabled="saving"
      mono
      :error="check && !check.free ? check.reason : undefined"
      :help="check?.free && !error ? `${value} is free` : undefined"
      help-ok
      data-autofocus
      @keydown.enter="valid && apply(Number(value))"
    />
    <p class="spm-text">Connect values and Copy .env use the new port. Projects that already have {{ saved?.from ?? current }} in their .env or Environment tab need the new value, e.g. <code class="spm-mono">{{ preview }}</code>.</p>
    <UiBanner v-if="error" tone="err" :title="saved?.port === Number(value) || saved?.input === value ? `${def.name} did not restart` : 'Could not change the port'">{{ error }}</UiBanner>
    <template #footer>
      <UiButton v-if="overridden" variant="quiet" size="md" :disabled="saving" @click="apply(null)">Use the default port</UiButton>
      <UiButton size="md" :disabled="saving" @click="emit('close')">{{ saved ? 'Close' : 'Cancel' }}</UiButton>
      <UiButton v-if="saved && saved.input === value" size="md" variant="primary" :loading="saving" @click="apply(saved.port)">Retry restart</UiButton>
      <UiButton v-else variant="primary" size="md" :disabled="!valid" :loading="saving" @click="apply(Number(value))">Change port and start</UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.spm-text { margin: 0; color: var(--muted); font-size: var(--text-sm); }
.spm-mono { font-family: var(--font-mono); font-size: var(--text-xs); }
</style>
