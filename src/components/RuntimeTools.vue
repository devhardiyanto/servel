<script setup lang="ts">
// Runtimes per tool (PHP, Node, Go, Python, dan tool dari Add tool), per lokasi
// (Windows atau distro WSL): tabel versi, menu ⋯, Use in project, install.
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRuntimeInstall } from '@/composables/useRuntimeInstall'
import { useProjectActions } from '@/composables/useProjectActions'
import { isActive, useProjectRuntime } from '@/composables/useProjectRuntime'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiChip from '@/components/ui/UiChip.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiMenu, { type MenuItem } from '@/components/ui/UiMenu.vue'
import UiModal from '@/components/ui/UiModal.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBox from '@/components/ui/SkeletonBox.vue'
import PhpExtensionsPanel from '@/components/PhpExtensionsPanel.vue'
import { useConfig } from '@/composables/useConfig'
import { useVersionContext } from '@/composables/useVersionContext'
import { useToast } from '@/composables/useToast'
import { toolLabel, type RuntimeTool } from '@/composables/useRuntimeInstall'
import RuntimeUseModal from '@/components/RuntimeUseModal.vue'
import RuntimeWhere from '@/components/RuntimeWhere.vue'
import AddToolModal from '@/components/AddToolModal.vue'
import { wslDistro } from '@/utils/wsl'

import { useDistroTools } from '@/composables/useDistroTools'
import { useToolInstallActions } from '@/composables/useToolInstallActions'

type Tool = RuntimeTool
interface VersionRow { version: string; installed: boolean; global: boolean; usedBy: string[] }
interface Overview { tool: string; global: string | null; versions: VersionRow[] }

const BUILTIN: { value: Tool; label: string; example: string }[] = [
  { value: 'php', label: 'PHP', example: '8.4' },
  { value: 'node', label: 'Node', example: '22' },
  { value: 'go', label: 'Go', example: '1.23' },
  { value: 'python', label: 'Python', example: '3.12' },
]

const { config, setActiveProject, removeExtraTool } = useConfig()
/** Tab: tool bawaan + tool dari Add tool (Flow L5–L6). */
const TOOLS = computed(() => [
  ...BUILTIN,
  ...(config.value.extraTools ?? []).filter((t) => !BUILTIN.some((b) => b.value === t)).map((t) => ({ value: t, label: toolLabel(t), example: 'latest' })),
])
const isExtra = computed(() => !BUILTIN.some((b) => b.value === tool.value))
const addToolOpen = ref(false)

const actionError = ref('')
const {
  distros, loc, distroMise, distroArg, installingMise, locOptions, checkDistroMise, pathTools,
  pathVersions, copyMiseCommand, copyPhpIni, openPhpIniFolder, installMiseInDistro,
} = useDistroTools(actionError, load)

async function removeToolTab(): Promise<void> {
  const t = tool.value
  tool.value = 'php'
  await removeExtraTool(t)
  toast.show(`Removed the ${toolLabel(t)} tab. Installed versions stay until you uninstall them.`)
}
const versionCtx = useVersionContext()
const toast = useToast()

const tool = ref<Tool>('php')
const meta = computed(() => TOOLS.value.find((t) => t.value === tool.value) ?? { value: tool.value, label: toolLabel(tool.value), example: 'latest' })
/** Cache per `lokasi|tool`. */
const data = ref<Partial<Record<string, Overview>>>({})
const key = (t: string = tool.value): string => `${loc.value}|${t}`
const loading = ref(false)
const loadError = ref('')
const busy = ref(false)

const projectsWithFolder = computed(() =>
  config.value.projects.filter((p) => p.path && (loc.value ? wslDistro(p.path) === loc.value : true)),
)

async function load(t: Tool = tool.value): Promise<void> {
  if (loc.value && !distroMise.value) return
  const k = key(t)
  if (!data.value[k]) loading.value = true
  loadError.value = ''
  try {
    data.value = {
      ...data.value,
      [k]: await invoke<Overview>('runtime_overview', {
        tool: t,
        projects: projectsWithFolder.value.map((p) => ({ name: p.name, path: p.path })),
        distro: distroArg.value,
      }),
    }
  } catch (err) {
    loadError.value = String(err)
  } finally {
    loading.value = false
  }
}
watch(tool, (t) => void load(t))

onMounted(async () => {
  await versionCtx.refresh()
  // Runtimes tidak punya pemilih project; versi diatur global atau per
  // project lewat "Use in project". Tray mengikuti konteks ini, jadi
  // kembalikan ke global supaya tray tidak menulis ke mise.toml project lama.
  if (config.value.activeProjectId) await setActiveProject(null)
  distros.value = await invoke<string[]>('wsl_distros').catch(() => [])
  // Distro yang tadi dipilih sudah tidak ada: kembali ke Windows.
  if (loc.value && !distros.value.includes(loc.value)) loc.value = ''
  else if (loc.value) await checkDistroMise()
  await load()
  // Versi global diganti dari popup tray: data tab itu sudah basi.
  unlistenGlobal = await listen<{ tool: Tool }>('runtime-global-changed', (e) => {
    const { [`|${e.payload.tool}`]: _stale, ...rest } = data.value
    data.value = rest
    if (e.payload.tool === tool.value && !loc.value) void load()
    void versionCtx.refresh()
  })
  // Halaman ditutup sebelum listen() selesai: lepas di sini.
  if (unmounted) unlistenGlobal()
})
let unlistenGlobal: UnlistenFn | null = null
let unmounted = false
onUnmounted(() => {
  unmounted = true
  unlistenGlobal?.()
})

const rows = computed(() => data.value[key()]?.versions ?? [])
const globalVersion = computed(() => rows.value.find((r) => r.global)?.version ?? data.value[key()]?.global ?? '')
/** Baris PATH (canvas L3): hanya di distro yang memakai mise. */
const pathRow = computed(() => (loc.value && distroMise.value ? pathVersions.value.find((t) => t.tool === tool.value) ?? null : null))
/** PHP version the extensions panel shows after an action on it. */
const extFocus = ref<string | null>(null)
const {
  isFresh, newVersion, installing, installLine, install,
  failedInstall, canRetryInstall, retryInstall, cancelInstall,
} = useToolInstallActions(tool, actionError, extFocus, (installedTool, location, madeGlobal) => {
  const { [`${location}|${installedTool}`]: _stale, ...rest } = data.value
  data.value = rest
  if (installedTool === tool.value && location === loc.value) void load()
  if (madeGlobal) void versionCtx.refresh()
})

/** Persen terakhir yang dicetak mise; null = bar bergerak tanpa angka. */
const installPercent = computed(() => {
  const m = /(\d{1,3})(?:\.\d+)?%/.exec(installLine.value)
  return m ? Math.min(100, Number(m[1])) : null
})
/** Panel extension hanya untuk PHP di PC ini; baris versinya memilih isi panel. */
const hasPanel = computed(() => tool.value === 'php' && !loc.value)
const shownVersion = ref('')

// Aksi per versi
function menuItems(r: VersionRow): MenuItem[] {
  if (!r.installed) return [{ id: 'install', label: `Install ${meta.value.label} ${r.version}` }]
  return [
    { id: 'global', label: 'Set as global', icon: 'sliders', disabled: r.global },
    { id: 'use', label: 'Use in project…', icon: 'folder', disabled: projectsWithFolder.value.length === 0 },
    {
      id: 'remove',
      label: `Remove ${meta.value.label} ${r.version}…`,
      icon: 'trash',
      separator: true,
      danger: true,
      disabled: r.global || r.usedBy.length > 0,
      hint: r.global ? 'global' : r.usedBy.length ? 'in use' : undefined,
    },
  ]
}

async function run(fn: () => Promise<unknown>, done: string, action?: { label: string; run: () => void }): Promise<void> {
  busy.value = true
  actionError.value = ''
  try {
    await fn()
    toast.show(done, action ? { action } : {})
    await Promise.all([load(), versionCtx.refresh()])
  } catch (err) {
    actionError.value = String(err)
  } finally {
    busy.value = false
  }
}

const projectActions = useProjectActions()
const projectRuntime = useProjectRuntime()
const usingRow = ref<VersionRow | null>(null)
// "Use in project…" di toast pemasangan membuka dialog yang sama dengan menu ⋯.
const { pageOpen, useRequest } = useRuntimeInstall()
onMounted(() => (pageOpen.value = true))
onUnmounted(() => (pageOpen.value = false))
watch(useRequest, async (r) => {
  if (!r) return
  useRequest.value = null
  loc.value = r.distro ?? ''
  tool.value = r.tool
  await load(r.tool)
  usingRow.value = rows.value.find((x) => x.version === r.version) ?? null
})
const removingRow = ref<VersionRow | null>(null)

function onMenu(r: VersionRow, id: string): void {
  if (id === 'install') void install(r.version)
  else if (id === 'global') {
    if (tool.value === 'php') extFocus.value = r.version
    void run(() => invoke('runtime_set_global', { tool: tool.value, version: r.version, distro: distroArg.value }), `${meta.value.label} ${r.version} is now the global version${loc.value ? ` in ${loc.value}` : ''}`)
  } else if (id === 'use') usingRow.value = r
  else if (id === 'remove') removingRow.value = r
}

function currentFor(name: string): string {
  return rows.value.find((x) => x.usedBy.includes(name))?.version ?? ''
}

async function useIn(projectId: string): Promise<void> {
  const r = usingRow.value
  const p = config.value.projects.find((x) => x.id === projectId)
  if (!r || !p) return
  usingRow.value = null
  const active = isActive(projectRuntime.stateOf(p.id))
  if (tool.value === 'php') extFocus.value = r.version
  await run(
    () => invoke('runtime_use_in', { tool: tool.value, version: r.version, path: p.path, distro: distroArg.value }),
    `${p.name} now uses ${meta.value.label} ${r.version}.${active ? ' Restart it to apply.' : ''}`,
    active ? { label: 'Restart', run: () => void projectActions.restart(p) } : undefined,
  )
}

async function confirmRemove(): Promise<void> {
  const r = removingRow.value
  if (!r) return
  removingRow.value = null
  await run(() => invoke('runtime_uninstall', { tool: tool.value, version: r.version, distro: distroArg.value }), `Removed ${meta.value.label} ${r.version}`)
}

const tabs = computed(() => TOOLS.value.map((t) => ({ value: t.value, label: t.label })))
</script>

<template>
  <div class="rtt">
    <!-- Judul dan pilihan tool satu baris. -->
    <div class="rtt-head">
      <h1 class="rtt-title">Runtimes</h1>
      <UiSegmented :model-value="tool" :options="tabs" label="Tool" @update:model-value="tool = $event as Tool" />
      <UiButton variant="quiet" @click="addToolOpen = true"><UiIcon name="plus" />Add tool</UiButton>
      <UiButton v-if="isExtra" variant="quiet" @click="removeToolTab">Remove tab</UiButton>
      <span class="rtt-sp"></span>
      <UiSegmented v-if="distros.length" v-model="loc" :options="locOptions" label="Where" />
      <span class="rtt-via">via mise {{ loc ? (distroMise ?? '') : (versionCtx.ctx.value?.miseVersion ?? '') }}</span>
    </div>

    <!-- Versi di kiri, PHP extensions sebagai panel di kanan. -->
    <div class="rtt-cols" :class="{ 'rtt-cols--split': loc === '' || distroMise }">
    <div class="rtt-main">
    <UiBanner v-if="versionCtx.untrustedPath.value" tone="warn" title="mise.toml is not trusted yet">
      <code class="rtt-mono">{{ versionCtx.untrustedPath.value }}</code>: mise ignores this file until you trust it.
      <template #actions><UiButton @click="versionCtx.trust(versionCtx.untrustedPath.value!)">Trust</UiButton></template>
    </UiBanner>

    <EmptyState v-if="loc && distroMise === null" :title="`mise is not installed in ${loc}`" icon="layers">
      Kova installs and switches versions in the distro with mise, like on Windows. It goes into your home folder there (~/.local/bin); nothing else changes.
      <span class="rtt-cmd"><code class="rtt-mono">curl https://mise.run | sh</code></span>
      <span v-if="pathTools.length" class="rtt-path">
        Found on PATH in {{ loc }}: {{ pathTools.map((t) => `${t.tool} ${t.version}`).join(' · ') }}. Kova cannot switch these versions.
      </span>
      <template #actions>
        <UiButton variant="accent" :loading="installingMise" @click="installMiseInDistro">Install mise in {{ loc }}</UiButton>
        <UiButton variant="quiet" @click="copyMiseCommand">Copy command</UiButton>
      </template>
    </EmptyState>
    <div v-else-if="loc && distroMise === undefined" class="rtt-loading" aria-busy="true">
      <span class="rtt-dim">Checking {{ loc }}…</span>
    </div>
    <div v-else-if="loading" class="rtt-loading" aria-busy="true">
      <span class="rtt-dim">Loading installed {{ meta.label }} versions…</span>
      <SkeletonBox v-for="n in 3" :key="n" width="100%" height="36px" />
    </div>
    <UiBanner v-else-if="loadError" tone="err" :title="`Could not read ${meta.label} versions`">
      {{ loadError }}
      <template #actions><UiButton @click="load()">Retry</UiButton></template>
    </UiBanner>

    <template v-else>
      <EmptyState v-if="rows.length === 0 && !pathRow" :title="`No ${meta.label} versions yet`" icon="lines">
        Install one here, or add {{ tool }} to a project's mise.toml. Kova installs it with mise.
      </EmptyState>
      <table v-else class="rtt-table">
        <thead>
          <tr><th scope="col">Version</th><th scope="col">Scope</th><th scope="col">Used by</th><th scope="col"><span class="sr-only">Actions</span></th></tr>
        </thead>
        <tbody>
          <tr v-for="r in rows" :key="r.version" :class="{ 'rtt-row--on': hasPanel && r.installed && shownVersion === r.version }">
            <td class="rtt-mono rtt-ver">
              <button v-if="hasPanel && r.installed" type="button" class="rtt-pickver" :aria-pressed="shownVersion === r.version" :title="`Show the extensions of PHP ${r.version}`" @click="extFocus = r.version">{{ r.version }}</button>
              <template v-else>{{ r.version }}</template>
            </td>
            <td>
              <UiChip v-if="r.global" tone="accent">global</UiChip>
              <UiChip v-if="!r.global && r.usedBy.length">project</UiChip>
              <UiChip v-else-if="isFresh(r.version)" tone="ok">new</UiChip>
              <UiChip v-if="!r.installed" tone="warn">not installed</UiChip>
            </td>
            <td class="rtt-used">{{ r.usedBy.length ? r.usedBy.join(', ') : 'Not used' }}</td>
            <td class="rtt-act">
              <!-- Versi yang diminta project tetapi belum terpasang: aksi utamanya langsung terlihat. -->
              <UiButton
                v-if="!r.installed"
                size="sm"
                :disabled="!!installing || busy"
                :aria-label="`Install ${meta.label} ${r.version}`"
                @click="install(r.version)"
              >Install</UiButton>
              <UiButton v-if="r.installed && !r.global && !r.usedBy.length && !isFresh(r.version)" variant="quiet" :disabled="busy" :aria-label="`Remove ${meta.label} ${r.version}`" @click="removingRow = r">Remove</UiButton>
              <UiMenu v-if="r.installed" :items="menuItems(r)" :label="`${meta.label} ${r.version} actions`" @select="onMenu(r, $event)" />
            </td>
          </tr>
          <tr v-if="pathRow" title="Installed outside mise. Kova cannot switch or remove it.">
            <td class="rtt-mono rtt-ver">{{ pathRow.version }}</td>
            <td><UiChip>PATH</UiChip></td>
            <td class="rtt-used rtt-mono">{{ pathRow.package ? `apt · ${pathRow.path}` : pathRow.path }}</td>
            <td class="rtt-act"><span class="sr-only">Installed outside mise. Kova cannot switch or remove it.</span></td>
          </tr>
        </tbody>
      </table>
      <p v-if="pathRow" class="rtt-dim">
        PATH = {{ meta.label }} {{ pathRow.version }} installed in {{ loc }} without mise{{ pathRow.package ? ` (apt package ${pathRow.package})` : '' }}.
        It runs where no mise version applies. Kova cannot switch or remove it.
      </p>
    </template>

    <UiBanner v-if="installing" tone="info" :title="`Installing ${toolLabel(installing.tool)} ${installing.version}${installing.distro ? ` in ${installing.distro}` : ''}`">
      <progress class="ui-progress rtt-progress" v-bind="installPercent === null ? {} : { value: installPercent, max: 100 }" aria-label="Install progress"></progress>
      <code class="rtt-mono">{{ installLine || 'starting mise…' }}</code>
      <template #actions><UiButton @click="cancelInstall">Cancel</UiButton></template>
    </UiBanner>
    <UiBanner v-if="actionError" tone="err" :title="canRetryInstall ? `Could not install ${meta.label} ${failedInstall?.version}` : `mise could not finish the ${meta.label} change`">
      {{ actionError }}
      <template v-if="canRetryInstall" #actions><UiButton :disabled="!!installing" @click="retryInstall">Retry</UiButton></template>
    </UiBanner>

    <div v-if="!loc || distroMise" class="rtt-install">
      <span class="rtt-label" aria-hidden="true">Install version</span>
      <UiInput
        v-model="newVersion"
        width="160px"
        mono
        :placeholder="`e.g. ${meta.example}`"
        :aria-label="`Install ${meta.label} version`"
        :disabled="!!installing"
        @keydown.enter="install()"
      />
      <UiButton variant="accent" :disabled="!newVersion.trim() || !!installing || busy" @click="install()">Install</UiButton>
      <span class="rtt-dim">Used by = projects whose mise.toml asks for this version. Global = the version outside any project.</span>
    </div>
    </div>

    <aside v-if="tool === 'php' && !loc" class="rtt-side" aria-label="PHP extensions">
      <PhpExtensionsPanel class="rtt-ext" :focus-version="extFocus" @shown="shownVersion = $event; extFocus = $event" />
    </aside>
    <RuntimeWhere
      v-else-if="!loc || distroMise"
      class="rtt-side"
      :tool="tool"
      :label="meta.label"
      :loc="loc"
      :global-version="globalVersion"
      :installed="rows.filter((r) => r.installed).length"
      :mise="(loc ? distroMise : versionCtx.ctx.value?.miseVersion) ?? null"
      :has-wsl="distros.length > 0"
      @open-ini="openPhpIniFolder"
      @copy-ini="copyPhpIni"
    />
    </div>

    <AddToolModal :open="addToolOpen" :distros="distros" @close="addToolOpen = false" @added="(t) => (tool = t)" />
    <RuntimeUseModal :version="usingRow?.version ?? null" :tool="tool" :label="meta.label" :projects="projectsWithFolder" :current-for="currentFor" @close="usingRow = null" @use="useIn" />

    <UiModal :open="!!removingRow" :title="removingRow ? `Remove ${meta.label} ${removingRow.version}?` : ''" size="sm" danger @close="removingRow = null">
      <p class="rtt-text">mise uninstalls it from this PC. No project or the global config asks for it. You can install it again later.</p>
      <template #footer>
        <UiButton size="md" data-autofocus @click="removingRow = null">Cancel</UiButton>
        <UiButton variant="danger" size="md" @click="confirmRemove">Remove</UiButton>
      </template>
    </UiModal>
  </div>
</template>

<style scoped src="./RuntimeTools.css"></style>
