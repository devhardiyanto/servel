<script setup lang="ts">
import UiButton from '@/components/ui/UiButton.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import UiInput from '@/components/ui/UiInput.vue'
import { onMounted, computed, inject, nextTick, ref, watch } from 'vue'
import { useLogs } from '@/composables/useLogs'
import { useServices } from '@/composables/useServices'
import { useConfig } from '@/composables/useConfig'
import { useEngineRecovery } from '@/composables/useEngineRecovery'
import { SetViewKey } from '@/types/navigation'
import { sourceColor } from '@/utils/logColors'
import { useSourceLabel } from '@/composables/useSourceLabel'
import ServiceRow from '@/components/ServiceRow.vue'
import ServiceDetail from '@/components/ServiceDetail.vue'
import PanelSplitter from '@/components/ui/PanelSplitter.vue'
import { usePanelWidth } from '@/composables/usePanelWidth'
import SkeletonBox from '@/components/ui/SkeletonBox.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiStatusNotice from '@/components/ui/UiStatusNotice.vue'
import UiModal from '@/components/ui/UiModal.vue'
import UiMenu, { type MenuItem } from '@/components/ui/UiMenu.vue'
import AddServiceModal from '@/components/AddServiceModal.vue'
import ServicePortModal from '@/components/ServicePortModal.vue'
import { useServiceMenu } from '@/composables/useServiceMenu'

const SKELETON_ROW_COUNT = 9

const setView = inject(SetViewKey)!

// Panel Connect: satu service terbuka sekaligus.
const connectId = ref<string | null>(null)
// Lebar panel service bisa diseret; seret habis ke kanan = tutup panel.
const SVC_PANEL = { default: 400, min: 300, max: 560 }
const svcPanel = usePanelWidth('services', SVC_PANEL)
/** Panel ditutup pengguna: jangan dibuka lagi sendiri selama Kova berjalan. */
const PANEL_CLOSED = 'kova-services-panel-closed'
function toggleConnect(id: string): void {
  connectId.value = connectId.value === id ? null : id
  if (connectId.value) sessionStorage.removeItem(PANEL_CLOSED)
  else sessionStorage.setItem(PANEL_CLOSED, '1')
}
function closePanel(): void {
  connectId.value = null
  sessionStorage.setItem(PANEL_CLOSED, '1')
}
/** Jendela lebar: panel Connect langsung terbuka untuk service pertama yang dipakai. */
function openFirstPanel(): void {
  if (connectId.value || engineDown.value || window.innerWidth < 1100 || sessionStorage.getItem(PANEL_CLOSED)) return
  const ids = definitions.value.map((d) => d.id)
  connectId.value = ids.find((id) => uiState.value[id]?.status === 'running') ?? ids.find((id) => uiState.value[id]?.selected) ?? ids[0] ?? null
}
// Service yang baru dibuka (mis. custom service baru di kelompok paling bawah) dibawa ke layar.
watch(connectId, async (id) => {
  if (!id) return
  await nextTick()
  document.querySelector('.svc-row:has(.svc-id[aria-expanded="true"])')?.scrollIntoView({ block: 'nearest' })
})
const connectDef = computed(() => definitions.value.find((d) => d.id === connectId.value) ?? null)

const { lines: logLines } = useLogs()
const sourceLabel = useSourceLabel()
/** Satu baris terakhir saja; log lengkap ada di layar Logs. */
const lastLog = computed(() => logLines.value[logLines.value.length - 1] ?? null)
const {
  engineStatus, engine, engineLabel, engineLastError, refreshingEngine,
  handleEngineRefresh, canSwitchToWslc, switchToWslc,
} = useEngineRecovery()

const {
  uiState,
  coreServices,
  additionalServices,
  customServices,
  runningCount,
  selectedCount,
  selectedIds,
  hasStarting,
  hasStopping,
  definitions,
  serviceError,
  portConflicts,
  load: loadServices,
  toggle,
  setSelectedIds,
  reconcileSelectedWithRunning,
  applyProfile,
  start,
  stop,
  stopAll,
  dismissPortConflicts,
  startIgnoringConflicts,
} = useServices()

const serviceGroups = computed(() =>
  [
    { label: 'Core', items: coreServices.value },
    { label: 'Additional', items: additionalServices.value },
    { label: 'Custom', items: customServices.value },
  ].filter((g) => g.items.length > 0),
)

const profiles = computed(() => useConfig().config.value.profiles)
const activeProfileId = computed(() => useConfig().config.value.activeProfileId)
const activeProfileName = computed(() => profiles.value.find((p) => p.id === activeProfileId.value)?.name ?? 'this profile')

/**
 * Tombol utama memakai nama profil selama pilihan sama dengan isi profil
 * aktif ("Start Acme · 5"). Begitu switch diubah, tombol kembali menjadi
 * "Start selected".
 */
const selectionIsProfile = computed(() => {
  const p = profiles.value.find((x) => x.id === activeProfileId.value)
  if (!p || p.serviceIds.length === 0) return false
  const sel = new Set(selectedIds.value)
  return sel.size === p.serviceIds.length && p.serviceIds.every((id) => sel.has(id))
})
const startingCount = computed(() => Object.values(uiState.value).filter((s) => s.status === 'starting').length)
/** Profile whose empty-state banner the user closed with "Show all services". */
const emptyDismissed = ref<string | null>(null)
/**
 * Tombol utama (canvas D2) bekerja pada pilihan: profil aktif bila pilihannya
 * sama dengan isi profil, selain itu "selected". Ada yang belum berjalan →
 * Start; semuanya berjalan → Stop. Stop all ada di menu ⋯.
 */
const target = computed(() => (selectionIsProfile.value ? activeProfileName.value : 'selected'))
const selectedIdle = computed(() => selectedIds.value.filter((id) => uiState.value[id]?.status !== 'running'))
const selectedRunning = computed(() => selectedIds.value.filter((id) => uiState.value[id]?.status === 'running'))
const isLinux = /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent)
/** Engine tidak menjawab: status dan RAM terakhir sudah tidak bisa dipercaya. */
const engineDown = computed(() => engineStatus.value === 'down' || engineStatus.value === 'missing')
const primaryIsStop = computed(() => selectedIdle.value.length === 0 && selectedRunning.value.length > 0)
const startLabel = computed(() => `Start ${target.value}`)
/** Satu port bentrok dan panel service itu terbuka: penjelasannya sudah di panel. */
const conflictBanner = computed(() => portConflicts.value.length > 0 && !portConflicts.value.every((c) => c.serviceId === connectId.value))
const headerMenu = computed<MenuItem[]>(() => [
  { id: 'stop-all', label: 'Stop all services', icon: 'stop', disabled: hasStopping.value || runningCount.value === 0, hint: runningCount.value === 0 ? 'none running' : undefined },
])
function onHeaderMenu(id: string): void {
  if (id === 'stop-all') void stopAll()
}

// Start / Retry dari baris service yang dipilih tetapi tidak berjalan.
function startOne(id: string): void {
  void start([id])
}

const {
  addOpen, editDef, portDef, deleteDef, removeDef, backupFirst, removeData, working,
  detailTab, canBackup, onServiceMenu, confirmDeleteData, confirmRemove, onCustomSaved,
} = useServiceMenu(connectId)

// Banner error service: Retry menyalakan lagi service yang gagal.
const runningRamMb = computed(() =>
  Object.values(uiState.value)
    .filter((s) => s.status === 'running' && s.memMb != null)
    .reduce((sum, s) => sum + (s.memMb ?? 0), 0),
)
const failedIds = computed(() => Object.values(uiState.value).filter((s) => s.error && s.status !== 'running').map((s) => s.id))
function retryFailed(): void {
  serviceError.value = null
  if (failedIds.value.length) void start(failedIds.value)
}

function onProfileChange(id: string): void {
  if (id) applyProfile(id)
}

onMounted(async () => {
  await loadServices()
  // Membaca ulang dari disk akan membuang perubahan yang masih menunggu ditulis.
  if (!useConfig().loaded.value) await useConfig().load().catch(() => {})

  const cfg = useConfig().config.value

  if (cfg.selectedServiceIds.length > 0) {
    setSelectedIds(cfg.selectedServiceIds)
  }

  // Container yang hidup lagi sendiri setelah reboot (unless-stopped) tampil dengan switch ON.
  reconcileSelectedWithRunning()
  openFirstPanel()
})


/** "Choose services" pada profil kosong membawa fokus ke switch pertama. */
function focusFirstSwitch(): void {
  const el = document.querySelector<HTMLElement>('.services-table [role="switch"]')
  el?.scrollIntoView({ block: 'nearest' })
  el?.focus()
}
</script>

<template>
  <div class="view view-dashboard">
    <div class="dashboard-content">
      <header class="sw-header">
        <h1 class="sw-title">Services</h1>
        <span class="sw-counter">{{ engineDown ? '–' : runningCount }}/{{ definitions.length }}</span>
        <div v-if="profiles.length > 0" class="sw-profile">
          <span class="sw-profile__label">profile</span>
          <UiInput
            as="select"
            width="160px"
            aria-label="Active profile"
            :model-value="activeProfileId ?? ''"
            :options="profiles.map((p) => ({ value: p.id, label: p.name }))"
            @update:model-value="onProfileChange"
          />
        </div>
        <div class="sw-actions">
          <UiButton size="md" @click="editDef = null; addOpen = true"><UiIcon name="plus" />Add service</UiButton>
          <UiButton v-if="hasStarting" variant="primary" size="md" loading>
            Starting {{ startingCount }} {{ startingCount === 1 ? 'service' : 'services' }}…
          </UiButton>
          <UiButton
            v-else-if="primaryIsStop"
            size="md"
            :disabled="hasStopping || engineDown"
            :aria-label="`Stop ${target}, ${selectedRunning.length} ${selectedRunning.length === 1 ? 'service' : 'services'}`"
            @click="stop(selectedRunning)"
          >
            <UiIcon name="stop" />Stop {{ target }}<span class="sw-start-count">{{ selectedRunning.length }}</span>
          </UiButton>
          <UiButton
            v-else
            variant="primary"
            size="md"
            :disabled="selectedIdle.length === 0 || engineDown"
            :aria-label="`${startLabel}, ${selectedIdle.length} ${selectedIdle.length === 1 ? 'service' : 'services'}`"
            @click="start()"
          >
            <UiIcon name="play" />{{ startLabel }}<span v-if="selectedIdle.length > 0" class="sw-start-count">{{ selectedIdle.length }}</span>
          </UiButton>
          <UiMenu :items="headerMenu" label="More service actions" @select="onHeaderMenu" />
        </div>
      </header>
    <UiBanner
      v-if="engineStatus === 'down' || engineStatus === 'missing'"
      tone="err"
      :title="`${engineLabel} is ${engineStatus === 'missing' ? 'not installed' : 'not responding'}`"
    >
      <template v-if="engine === 'wslc'">Run <code>wsl --update</code>, then Retry.</template>
      <template v-else-if="canSwitchToWslc">Start Docker Desktop, or switch to the built-in WSL containers.</template>
      <template v-else-if="isLinux">
        {{ engineStatus === 'missing' ? 'Install Docker Engine and the Compose plugin' : 'Start Docker' }} to use services<template v-if="engineStatus !== 'missing'"> (<code>sudo systemctl start docker</code>)</template>.
      </template>
      <template v-else>{{ engineStatus === 'missing' ? 'Install Docker Desktop' : 'Start Docker Desktop' }} to use services.</template>
      <span v-if="engineLastError"> ({{ engineLastError }})</span>
      Kova can't read service status. Data in the servel_* volumes is not affected.
      <template #actions>
        <UiButton variant="quiet" @click="setView('settings')">Engine settings</UiButton>
        <UiButton v-if="canSwitchToWslc" variant="accent" :disabled="refreshingEngine" @click="switchToWslc">
          Use WSL containers
        </UiButton>
        <UiButton :loading="refreshingEngine" @click="handleEngineRefresh">Retry</UiButton>
      </template>
    </UiBanner>

    <UiBanner
      v-if="conflictBanner"
      tone="warn"
      :title="portConflicts.length === 1 ? `Port ${portConflicts[0].port} is taken by another program` : 'Ports are taken by other programs'"
    >
      <template v-for="(c, i) in portConflicts" :key="c.serviceId + ':' + c.port">
        {{ c.serviceName }} ({{ c.port }})<span v-if="i < portConflicts.length - 1">, </span>
      </template>
      can't start on {{ portConflicts.length === 1 ? 'it' : 'them' }}.
      <template #actions>
        <UiButton
          v-if="portConflicts.length === 1"
          variant="accent"
          @click="portDef = definitions.find((d) => d.id === portConflicts[0].serviceId) ?? null; dismissPortConflicts()"
        >Change port…</UiButton>
        <UiButton @click="startIgnoringConflicts">Start anyway</UiButton>
        <UiButton variant="quiet" @click="dismissPortConflicts">Close</UiButton>
      </template>
    </UiBanner>

    <UiStatusNotice
      v-if="serviceError"
      tone="err"
      title="A service did not start"
      :detail="serviceError"
      :retryable="failedIds.length > 0"
      dismissible
      @retry="retryFailed"
      @dismiss="serviceError = null"
    />

    <section class="services-wrap">
      <UiBanner
        v-if="definitions.length > 0 && selectedCount === 0 && emptyDismissed !== (activeProfileId ?? '') && engineStatus !== 'down' && engineStatus !== 'missing'"
        class="sw-empty"
        tone="info"
        :title="`No services in ${activeProfileName} yet`"
      >
        Turn on the services this profile starts with the switches below. Projects that use {{ activeProfileName }} can start them together with the project.
        <template #actions>
          <UiButton variant="accent" @click="focusFirstSwitch">Choose services</UiButton>
          <UiButton variant="quiet" @click="emptyDismissed = activeProfileId ?? ''">Not now</UiButton>
        </template>
      </UiBanner>
      <div class="services-table">
        <template v-for="g in serviceGroups" :key="g.label">
          <h2 class="svc-group-label">{{ g.label }}</h2>
          <ServiceRow
            v-for="def in g.items"
            :key="def.id"
            :def="def"
            :state="uiState[def.id]"
            :connect-open="connectId === def.id"
            :unknown="engineDown"
            :port-taken="portConflicts.some((c) => c.serviceId === def.id)"
            @toggle="toggle"
            @connect="toggleConnect"
            @start="startOne"
            @menu="onServiceMenu"
          />
        </template>
        <template v-if="definitions.length === 0 && !serviceError">
          <p class="svc-loading" role="status">Asking {{ engineLabel }} for status…</p>
          <div
            v-for="i in SKELETON_ROW_COUNT"
            :key="`skeleton-${i}`"
            class="svc-row-skeleton"
            aria-busy="true"
            aria-label="Loading service"
          >
            <SkeletonBox width="28px" height="15px" radius="8px" />
            <SkeletonBox width="18px" height="18px" radius="4px" />
            <div class="svc-row-skeleton__id">
              <SkeletonBox width="60%" height="12px" />
              <SkeletonBox width="40%" height="9px" />
            </div>
            <SkeletonBox width="70px" height="11px" />
            <SkeletonBox width="50px" height="11px" />
            <SkeletonBox variant="chip" width="40px" height="14px" />
          </div>
        </template>
      </div>
      <div v-if="definitions.length > 0" class="sw-summary">
        <span v-if="engineDown">Status unknown until {{ engineLabel }} answers</span>
        <span v-else>{{ runningCount }} running<template v-if="runningRamMb > 0"> · {{ runningRamMb >= 1024 ? `${(runningRamMb / 1024).toFixed(1)} GB` : `${Math.round(runningRamMb)} MB` }}</template><template v-if="startingCount > 0"> · {{ startingCount }} starting</template></span>
        <span class="sw-sp"></span>
        <span>Engine: {{ engineLabel }}</span>
      </div>
    </section>

    <section class="log-wrap">
      <h2 class="log-wrap__label">Logs</h2>
      <p class="log-wrap__last" :class="{ 'log-wrap__last--err': lastLog?.level === 'error' }" :title="lastLog?.text">
        <template v-if="lastLog"><span class="log-wrap__src" :style="{ color: sourceColor(lastLog.src, lastLog.level) }">{{ sourceLabel(lastLog.src) }}</span>{{ lastLog.text }}</template>
        <template v-else>No output yet</template>
      </p>
      <UiButton variant="quiet" @click="setView('logs')">Open logs</UiButton>
    </section>
    </div>

    <PanelSplitter
      v-if="connectDef"
      v-model:width="svcPanel.width.value"
      v-bind="{ min: SVC_PANEL.min, max: SVC_PANEL.max, defaultWidth: SVC_PANEL.default }"
      controls="svc-detail"
      :label="`Resize ${connectDef.name} details`"
      @collapse="closePanel"
    />
    <aside
      v-if="connectDef"
      id="svc-detail"
      class="svc-detail"
      :aria-label="`${connectDef.name} details`"
      :style="{ width: `${svcPanel.width.value}px` }"
    >
      <ServiceDetail :key="connectDef.id" :def="connectDef" :focus-tab="detailTab?.id === connectDef.id ? detailTab : null" @close="closePanel" />
    </aside>

    <AddServiceModal :open="addOpen" :edit="editDef" @close="addOpen = false; editDef = null" @saved="onCustomSaved" />
    <ServicePortModal v-if="portDef" :open="!!portDef" :def="portDef" @close="portDef = null" @changed="(c) => c.projects.length && (connectId = c.serviceId)" />
    <UiModal :open="!!deleteDef" :title="`Delete ${deleteDef?.name ?? ''} data?`" size="sm" danger @close="deleteDef = null">
      <p class="sw-confirm">{{ deleteDef?.name }} stops, its volume{{ (deleteDef?.volumes?.length ?? 0) > 1 ? 's are' : ' is' }} deleted, and it starts again empty. Everything stored in it is gone. This cannot be undone.</p>
      <ul class="sw-confirm sw-mono"><li v-for="v in deleteDef?.volumes ?? []" :key="v">{{ v.split(':')[0] }}</li></ul>
      <label v-if="canBackup(deleteDef)" class="sw-check"><input v-model="backupFirst" type="checkbox"> Save a .sql backup to Downloads first</label>
      <template #footer>
        <UiButton size="md" data-autofocus @click="deleteDef = null">Cancel</UiButton>
        <UiButton variant="danger" size="md" :loading="working" @click="confirmDeleteData">Delete data</UiButton>
      </template>
    </UiModal>
    <UiModal :open="!!removeDef" :title="`Remove ${removeDef?.name ?? ''}?`" size="sm" danger @close="removeDef = null">
      <p class="sw-confirm">Kova stops {{ removeDef?.name }} and removes its container and its definition. Profiles stop listing it.</p>
      <label v-if="(removeDef?.volumes?.length ?? 0) > 0" class="sw-check"><input v-model="removeData" type="checkbox"> Also delete its data ({{ removeDef?.volumes?.map((v) => v.split(':')[0]).join(', ') }})</label>
      <template #footer>
        <UiButton size="md" data-autofocus @click="removeDef = null">Cancel</UiButton>
        <UiButton variant="danger" size="md" :loading="working" @click="confirmRemove">Remove service</UiButton>
      </template>
    </UiModal>
  </div>
</template>

<style scoped src="./Dashboard.css"></style>
