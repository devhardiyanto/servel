<script setup lang="ts">
import ServiceLogo from '@/components/ui/ServiceLogo.vue'
import { statsAt } from '@/composables/useServices'
import { computed } from 'vue'
import { useRestartLimits } from '@/composables/useRestartLimits'
import { keyOf } from '@/utils/restartLimit'
import type { ServiceDef, ServiceUiState } from '@/types/service'
import UiButton from '@/components/ui/UiButton.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import StatusDot, { type DotState } from '@/components/ui/StatusDot.vue'
import UiMenu, { type MenuItem } from '@/components/ui/UiMenu.vue'
import UiChip from '@/components/ui/UiChip.vue'

const props = defineProps<{
  def: ServiceDef
  state: ServiceUiState
  connectOpen?: boolean
  /** Engine tidak menjawab: status sebenarnya tidak diketahui. */
  unknown?: boolean
  /** Port-nya dipakai program lain. */
  portTaken?: boolean
}>()

const ramTitle = computed(() => {
  const ui = props.state
  if (ui?.status === 'running' && ui.memMb != null) {
    const t = statsAt.value ? new Date(statsAt.value).toTimeString().slice(0, 8) : ''
    return `Memory used by the container${t ? `, measured at ${t}` : ''}. Updates every 2 s on this screen.`
  }
  return `Not running. About ${props.def.ramEstimateMb} MB when it runs (estimate).`
})

/** Hanya angka terukur yang tampil; perkiraan cukup di tooltip. */
const ramDisplay = computed(() => {
  const ui = props.state
  if (ui?.status === 'running' && ui.memMb != null) {
    return `${Math.round(ui.memMb)} MB`
  }
  return '–'
})

const restarts = computed(() => useRestartLimits().recent.value[keyOf('service', props.def.id)]?.count ?? 0)

const emit = defineEmits<{
  toggle: [id: string]
  connect: [id: string]
  /** Start ulang service yang dipilih tetapi tidak berjalan. */
  start: [id: string]
  /** Item menu ⋯ (restart, shell, port, logs, edit, delete-data, remove). */
  menu: [id: string, action: string]
}>()

const menuItems = computed<MenuItem[]>(() => {
  const running = props.state?.status === 'running'
  const hasData = (props.def.volumes?.length ?? 0) > 0
  const items: MenuItem[] = [
    { id: 'restart', label: 'Restart', icon: 'restart', disabled: !running },
    { id: 'shell', label: 'Open shell', icon: 'terminal', disabled: !running, hint: running ? undefined : 'start it first' },
    { id: 'port', label: 'Change port…', icon: 'sliders', disabled: props.def.ports.length === 0 },
    { id: 'logs', label: 'View logs', icon: 'lines' },
  ]
  if (props.def.custom) items.push({ id: 'edit', label: 'Edit service…', icon: 'edit' })
  items.push({ id: 'delete-data', label: 'Delete data…', icon: 'trash', danger: true, separator: true, disabled: !hasData })
  if (props.def.custom) items.push({ id: 'remove', label: 'Remove service…', icon: 'trash', danger: true })
  return items
})

// Toggle on tetapi service berhenti atau gagal: tampilkan keadaannya dan tombol start.
const idle = computed(() => {
  const s = props.state.status
  return s === 'stopped' || s === 'not_created' || s === 'error'
})
const failed = computed(() => !props.unknown && idle.value && (!!props.state.error || !!props.portTaken))
const selectedIdle = computed(() => !props.unknown && props.state.selected && idle.value && !failed.value)

function formatPorts(def: ServiceDef): string {
  return def.ports.map((p) => `:${p.host}`).join(' / ')
}

function imageTag(def: ServiceDef): string {
  const parts = def.image.split(':')
  return parts.length > 1 ? `${parts[0].split('/').pop()}:${parts[1]}` : def.image
}

// Bentuk titik per status (lihat StatusDot): stopping → starting, error → exited.
const dot = computed<{ state: DotState; label: string }>(() => {
  if (props.unknown) return { state: 'stopped', label: 'unknown' }
  switch (props.state.status) {
    case 'running': return { state: 'running', label: 'running' }
    case 'starting': return { state: 'starting', label: 'starting' }
    case 'stopping': return { state: 'starting', label: 'stopping' }
    case 'error': return { state: 'exited', label: 'error' }
    default: return { state: 'stopped', label: 'stopped' }
  }
})
const statusLabel = computed(() => (props.portTaken && failed.value ? 'port in use' : failed.value ? 'failed' : selectedIdle.value ? 'not running' : dot.value.label))
</script>

<template>
  <div class="svc-row" :class="{ 'svc-row--enabled': state.selected }">
    <UiToggle
      size="sm"
      :on="state.selected"
      :label="`Run ${def.name}`"
      @click.stop="emit('toggle', def.id)"
    />
    <div class="svc-icon"><ServiceLogo :id="def.id" /></div>
    <!-- Tombol nama menutupi seluruh baris (::after), jadi klik di mana saja membuka detail. -->
    <button
      type="button"
      class="svc-id"
      :aria-expanded="connectOpen"
      :aria-label="`${def.name} details`"
      @click="emit('connect', def.id)"
    >
      <span class="svc-name">{{ def.name }}<UiChip v-if="def.custom" class="svc-custom" tone="accent">custom</UiChip></span>
      <span class="svc-version">{{ imageTag(def) }}<template v-if="restarts"> · restarted {{ restarts }}×</template></span>
    </button>
    <span class="svc-port">{{ formatPorts(def) }}</span>
    <span class="svc-ram" :title="ramTitle"><span aria-hidden="true">{{ ramDisplay }}</span><span class="sr-only">{{ ramDisplay === '–' ? 'Not running' : ramDisplay }}</span></span>
    <div class="svc-status-cell">
      <StatusDot :state="failed ? 'exited' : dot.state" :label="statusLabel" :title="failed ? state.error || 'Another program uses this port' : undefined" />
      <button
        v-if="failed || selectedIdle"
        type="button"
        class="svc-act"
        :title="failed ? state.error ? `${def.name} failed: ${state.error}` : `Start ${def.name}` : `Start ${def.name}`"
        @click.stop="emit('start', def.id)"
      >{{ failed ? 'Retry' : 'Start' }}<span class="sr-only"> {{ def.name }}</span></button>
    </div>
    <UiButton
      variant="quiet"
      class="svc-connect"
      :aria-expanded="connectOpen"
      :title="`Connection details for ${def.name}`"
      @click.stop="emit('connect', def.id)"
    >Connect</UiButton>
    <span class="svc-menu" @click.stop>
      <UiMenu :items="menuItems" :label="`More actions for ${def.name}`" @select="emit('menu', def.id, $event)" />
    </span>
  </div>
</template>

<style scoped>
.svc-act {
  padding: 0;
  border: 0;
  background: none;
  font: inherit;
  font-size: var(--text-xs);
  color: var(--accent);
  cursor: pointer;
}
.svc-act:hover { text-decoration: underline; }
.svc-act:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; border-radius: 2px; }
.svc-row {
  display: grid;
  grid-template-columns: 36px 24px 1fr 100px 68px 84px 76px 32px;
  align-items: center;
  gap: var(--space-3);
  padding: 7px var(--space-4);
  font-family: var(--font-sans);
  font-size: var(--text-xs);
  position: relative;
  transition: background 0.18s var(--ease);
}
/* Kontrol lain di baris berada di atas lapisan klik tombol nama. */
.svc-row > :not(.svc-id, .svc-icon, .svc-port) { position: relative; z-index: 1; }

.svc-row:hover {
  background: color-mix(in srgb, var(--accent) 5%, transparent);
}

.svc-row--enabled {
  background: color-mix(in srgb, var(--accent) 5%, transparent);
}

.svc-icon {
  display: flex;
  align-items: center;
  justify-content: center;
  user-select: none;
}

.svc-id {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 1px;
  min-width: 0;
  padding: 0;
  border: 0;
  background: none;
  font: inherit;
  text-align: left;
  color: inherit;
  cursor: pointer;
}
.svc-id::after { content: ''; position: absolute; inset: 0; }
.svc-id:focus-visible { outline: none; }
.svc-id:focus-visible::after { outline: 2px solid var(--accent); outline-offset: -2px; border-radius: var(--radius-xs); }
.svc-id .svc-name { max-width: 100%; }

.svc-name {
  color: var(--text);
  font-size: var(--text-md);
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.svc-name, .svc-version { display: block; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.svc-version {
  font-family: var(--font-mono);
  color: var(--faint);
  font-size: var(--text-xs);
}

.svc-port {
  font-family: var(--font-mono);
  color: var(--muted);
  font-size: var(--text-xs);
}

.svc-ram {
  font-family: var(--font-mono);
  /* RAM hanya keterangan: abu, bukan warna peringatan. */
  color: var(--muted);
  text-align: right;
  font-size: var(--text-xs);
}

.svc-status-cell {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  justify-content: center;
  gap: 1px;
  min-width: 0;
}

.svc-connect {
  justify-self: end;
  padding: 2px 10px;
}
/* Tabel sempit (mis. panel Connect terbuka di jendela kecil): port tampil di
   panel Connect, jadi kolom port disembunyikan agar nama tidak terpotong. */
@container (max-width: 620px) {
  .svc-row { grid-template-columns: 36px 24px minmax(0, 1fr) 104px 60px 84px 32px; }
  .svc-connect { display: none; }
}
/* Lebih sempit lagi (jendela 900–1000 px dengan panel terbuka): detail sudah
   terbuka di samping dan nama baris membukanya, jadi Connect dan RAM
   disembunyikan agar status dan ⋯ tidak terpotong. */
@container (max-width: 480px) {
  .svc-row { grid-template-columns: 36px 24px minmax(0, 1fr) 84px 32px; }
  .svc-ram, .svc-port { display: none; }
}
@container (max-width: 340px) {
  .svc-row { grid-template-columns: 36px minmax(0, 1fr) 84px 32px; gap: var(--space-2); }
  .svc-icon { display: none; }
}
.svc-custom { margin-left: var(--space-2); vertical-align: middle; }
.svc-menu { display: flex; justify-content: center; }
</style>
