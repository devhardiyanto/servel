<script setup lang="ts">
// Runtimes per tool (PHP, Node, Go, Python, dan tool dari Add tool), per lokasi
// (Windows atau distro WSL): tabel versi, menu ⋯, Use in project, install.
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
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
import AddToolModal from '@/components/AddToolModal.vue'
import { wslDistro } from '@/utils/wsl'
import { frameworkTool } from '@/utils/framework'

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

// Aksi per versi
function menuItems(r: VersionRow): MenuItem[] {
  if (!r.installed) return [{ id: 'install', label: `Install ${meta.value.label} ${r.version}` }]
  return [
    { id: 'global', label: 'Set as global', disabled: r.global },
    { id: 'use', label: 'Use in project…', disabled: projectsWithFolder.value.length === 0 },
    {
      id: 'remove',
      label: `Remove ${meta.value.label} ${r.version}…`,
      separator: true,
      danger: true,
      disabled: r.global || r.usedBy.length > 0,
      hint: r.global ? 'global' : r.usedBy.length ? 'in use' : undefined,
    },
  ]
}

async function run(fn: () => Promise<unknown>, done: string): Promise<void> {
  busy.value = true
  actionError.value = ''
  try {
    await fn()
    toast.show(done)
    await Promise.all([load(), versionCtx.refresh()])
  } catch (err) {
    actionError.value = String(err)
  } finally {
    busy.value = false
  }
}

const usingRow = ref<VersionRow | null>(null)
const usePick = ref('')
const useShowAll = ref(false)
/** Projects of this tool: detected kind, or a mise.toml that already pins it. */
const useCandidates = computed(() => {
  const all = projectsWithFolder.value
  if (useShowAll.value) return all
  return all.filter((p) => frameworkTool(p.kind) === tool.value || !!currentFor(p.name))
})
watch(usingRow, (r) => {
  useShowAll.value = false
  usePick.value = r ? (useCandidates.value.find((p) => currentFor(p.name) !== r.version)?.id ?? useCandidates.value[0]?.id ?? '') : ''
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

async function useIn(projectId = usePick.value): Promise<void> {
  const r = usingRow.value
  const p = config.value.projects.find((x) => x.id === projectId)
  if (!r || !p) return
  usingRow.value = null
  if (tool.value === 'php') extFocus.value = r.version
  await run(
    () => invoke('runtime_use_in', { tool: tool.value, version: r.version, path: p.path, distro: distroArg.value }),
    `${p.name} now uses ${meta.value.label} ${r.version}. Restart it to apply.`,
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
    <div class="rtt-cols" :class="{ 'rtt-cols--split': tool === 'php' && !loc }">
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
          <tr v-for="r in rows" :key="r.version">
            <td class="rtt-mono rtt-ver">{{ r.version }}</td>
            <td>
              <UiChip v-if="r.global" tone="accent">global</UiChip>
              <UiChip v-if="isFresh(r.version)" tone="ok">new</UiChip>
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
              <UiMenu v-else :items="menuItems(r)" :label="`${meta.label} ${r.version} actions`" @select="onMenu(r, $event)" />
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
      <PhpExtensionsPanel class="rtt-ext" :focus-version="extFocus" />
    </aside>
    <!-- Canvas L8: php.ini di distro belum diatur Kova; jelaskan, jangan tampilkan milik Windows. -->
    <aside v-else-if="tool === 'php' && loc" class="rtt-side rtt-wslext" aria-labelledby="rtt-wslext-h">
      <h2 id="rtt-wslext-h" class="rtt-wslext__h">PHP extensions in {{ loc }}</h2>
      <p>
        Kova manages extensions only for PHP on Windows. The PHP versions in {{ loc }} keep their own php.ini,
        and Kova does not change it.
      </p>
      <p>
        To turn an extension on there, run <code>php --ini</code> in {{ loc }} to see which php.ini that PHP reads,
        edit it, then restart the project.
      </p>
      <div class="rtt-wslext__btns">
        <UiButton @click="openPhpIniFolder">Open php.ini folder</UiButton>
        <UiButton variant="quiet" @click="copyPhpIni">Copy php --ini</UiButton>
      </div>
    </aside>
    </div>

    <AddToolModal :open="addToolOpen" :distros="distros" @close="addToolOpen = false" @added="(t) => (tool = t)" />
    <UiModal :open="!!usingRow" :title="usingRow ? `Use ${meta.label} ${usingRow.version} in a project` : ''" @close="usingRow = null">
      <p class="rtt-text">Kova writes <code class="rtt-mono">{{ tool }} = "{{ usingRow?.version }}"</code> to the project's mise.toml.</p>
      <div class="rtt-pick" role="radiogroup" :aria-label="`Project for ${meta.label} ${usingRow?.version}`">
        <label v-for="p in useCandidates" :key="p.id" class="rtt-pick__row">
          <input v-model="usePick" type="radio" name="rtt-use" :value="p.id" />
          <span class="rtt-pick__lbl">
            <span class="rtt-pick__name">{{ p.name }}</span>
            <span class="rtt-dim">{{ currentFor(p.name) ? `now ${meta.label} ${currentFor(p.name)} · mise.toml` : `uses the global ${meta.label}` }}</span>
          </span>
        </label>
        <p v-if="useCandidates.length === 0" class="rtt-dim">No project uses {{ meta.label }} yet.</p>
      </div>
      <p class="rtt-dim">
        <template v-if="!useShowAll">Only projects that use {{ meta.label }} are listed. </template>The project restarts only when you say so.
        <button v-if="!useShowAll && useCandidates.length < projectsWithFolder.length" type="button" class="rtt-link" @click="useShowAll = true">Show all projects</button>
      </p>
      <template #footer>
        <UiButton variant="quiet" size="md" @click="usingRow = null">Cancel</UiButton>
        <UiButton variant="primary" size="md" :disabled="!usePick" @click="useIn()">Use {{ meta.label }} {{ usingRow?.version }}</UiButton>
      </template>
    </UiModal>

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
