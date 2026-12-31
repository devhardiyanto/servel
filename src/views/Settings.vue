<script setup lang="ts">
import UiBanner from '@/components/ui/UiBanner.vue'
import { sentence } from '@/utils/sentence'
import UiButton from '@/components/ui/UiButton.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import { useToast } from '@/composables/useToast'
import { ref, computed, inject, onMounted, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getVersion } from '@tauri-apps/api/app'
import { appDataDir } from '@tauri-apps/api/path'
import { useVersionContext } from '@/composables/useVersionContext'
import { SetViewKey } from '@/types/navigation'
import { useConfig } from '@/composables/useConfig'
import ResetSettings from '@/components/settings/ResetSettings.vue'
import SettingRow from '@/components/SettingRow.vue'
import { editorSpike, setEditorSpike } from '@/editor/api'
import KovaEditorSettings from '@/editor/EditorSettings.vue'
import { dumpsEnabled, loadDumpsEnabled, setDumpsEnabled } from '@/composables/useDumps'
import DefenderSetting from '@/components/DefenderSetting.vue'
import { useServiceSettings } from '@/composables/useServiceSettings'
import { useEngineSettings } from '@/composables/useEngineSettings'
import { useSystemIntegration } from '@/composables/useSystemIntegration'
import ServiceSettings from '@/components/settings/ServiceSettings.vue'
import EngineSettings from '@/components/settings/EngineSettings.vue'
import CommandLineSettings from '@/components/settings/CommandLineSettings.vue'
import AboutSettings from '@/components/settings/AboutSettings.vue'
import RuntimeSettings from '@/components/settings/RuntimeSettings.vue'

type SettingsNav = 'general' | 'services' | 'sites' | 'php_node' | 'editor' | 'about'

const setView = inject(SetViewKey)!

const {
  config,
  loaded,
  load,
  saveFailed,
  saveFailedPatch,
  retryFailedSave,
  setAutoStart,
  setAutoStartProjects,
  setRememberSession,
  setMinimizeToTray,
  setNotifications,
  setUiScale,
  setStopServicesOnQuit,
} = useConfig()

const SETTING_NAMES: Record<string, string> = {
  autoStart: 'Start services', autoStartProjects: 'Start projects', rememberSession: 'Remember last session',
  minimizeToTray: 'Keep running in the tray', notifications: 'Notify me', uiScale: 'Interface size',
  stopServicesOnQuit: 'Stop services when Kova quits',
}
const failedNames = computed(() => Object.keys(saveFailedPatch.value).map((k) => SETTING_NAMES[k]).filter(Boolean).join(', '))
onUnmounted(() => (saveFailed.value = ''))

/** Which projects the "start on launch" switch covers, as on the canvas. */
const launchProjectsDesc = computed(() => {
  const names = config.value.projects.filter((p) => p.autoStart).map((p) => p.name)
  if (names.length === 0) return 'No project is marked yet. Turn it on per project in ⋯ → Project settings.'
  return `${names.length} ${names.length === 1 ? 'project' : 'projects'}: ${names.join(', ')}`
})

// Settings tampil sebagai dua halaman di navigasi kiri: "settings"
// (General, Services, About) dan "runtimes" (PHP/Node, runtime lain, extension).
const props = withDefaults(defineProps<{ mode?: 'settings' | 'runtimes' }>(), { mode: 'settings' })
const activeNav = ref<SettingsNav>(props.mode === 'runtimes' ? 'php_node' : 'general')

// Simpan draf profil dan pilihan dump ketika berpindah tab.
const serviceSettings = useServiceSettings()
const engineSettings = useEngineSettings()
const { platform, fetchComposePath, checkEngine } = engineSettings
const integration = useSystemIntegration()
const { autostartOn, autostartBusy, autostartError, toggleAutostart, checkWindowsCli } = integration

const version = ref<string>('')

// Diagnostics di About.
const dataDir = ref('')
const toast = useToast()
void loadDumpsEnabled()
async function toggleDumps(): Promise<void> {
  try {
    await setDumpsEnabled(!dumpsEnabled.value)
    if (dumpsEnabled.value) toast.show('Dumps is on. Restart running PHP projects to catch their dumps.')
  } catch (e) {
    toast.show(`Could not change Dumps: ${String(e)}`)
  }
}
async function loadDataDir(): Promise<void> {
  try {
    dataDir.value = await appDataDir()
  } catch {
    dataDir.value = ''
  }
}
const versionCtx = useVersionContext()

onMounted(async () => {
  if (!loaded.value) await load()
  try {
    platform.value = await invoke<string>('get_platform')
    if (platform.value === 'windows') {
      checkWindowsCli()
    }
  } catch {
    /* default windows */
  }
  await fetchComposePath()
  await checkEngine()
  void versionCtx.refresh()
  try {
    version.value = await getVersion()
    void loadDataDir()
  } catch {
    version.value = ''
  }
})
</script>

<template>
  <div class="view view-settings">
    <!-- Judul layar seperti layar lain. -->
    <header v-if="props.mode === 'settings'" class="settings-head"><h1 class="settings-h1">Settings</h1></header>
    <div class="settings-body">
      <nav v-if="props.mode === 'settings'" class="settings-nav">
        <button
          class="snav-item"
          :class="{ 'snav-item--active': activeNav === 'general' }"
          :aria-current="activeNav === 'general' ? 'page' : undefined"
          @click="activeNav = 'general'"
        >General</button>
        <button
          class="snav-item"
          :class="{ 'snav-item--active': activeNav === 'services' }"
          :aria-current="activeNav === 'services' ? 'page' : undefined"
          @click="activeNav = 'services'"
        >Services</button>
        <button
          v-if="editorSpike"
          class="snav-item"
          :class="{ 'snav-item--active': activeNav === 'editor' }"
          :aria-current="activeNav === 'editor' ? 'page' : undefined"
          @click="activeNav = 'editor'"
        >Editor</button>
        <button
          class="snav-item"
          :class="{ 'snav-item--active': activeNav === 'about' }"
          :aria-current="activeNav === 'about' ? 'page' : undefined"
          @click="activeNav = 'about'"
        >About</button>
      </nav>

      <main class="settings-content" :class="{ 'settings-content--cards': props.mode === 'settings' }">
        <UiBanner v-if="saveFailed" class="settings-failed" tone="err" :title="failedNames ? `${failedNames} was not saved` : 'The setting was not saved'" dismissible @dismiss="saveFailed = ''">
          {{ sentence(saveFailed) }} The setting was put back.
          <template #actions><UiButton variant="accent" @click="retryFailedSave">Try again</UiButton></template>
        </UiBanner>
        <UiBanner v-if="autostartError && activeNav === 'general'" class="settings-failed" tone="err" title="Start Kova when you sign in was not saved" dismissible @dismiss="autostartError = ''">
          {{ sentence(autostartError) }} The switch was put back.
          <template #actions><UiButton variant="accent" :loading="autostartBusy" @click="toggleAutostart">Try again</UiButton></template>
        </UiBanner>
        <template v-if="activeNav === 'general'">
          <div class="settings-col">
          <div class="section-block">
            <h2 class="section-title">On launch</h2>

            <SettingRow
              label="Start Kova when you sign in"
              :desc="config.minimizeToTray ? 'Opens in the tray, without a window' : 'Opens Kova after you sign in'"
            >
              <UiToggle
                label="Start Kova when you sign in"
                :on="autostartOn"
                :disabled="autostartBusy"
                @click="toggleAutostart"
              />
            </SettingRow>

            <SettingRow
              label="Start services"
              desc="Start the saved service selection when Kova opens"
            >
              <UiToggle label="Start services when Kova opens" :on="config.autoStart" @click="setAutoStart(!config.autoStart)" />
            </SettingRow>

            <SettingRow
              label="Remember last session"
              desc="Keep the selected services between launches"
            >
              <UiToggle label="Remember last session" :on="config.rememberSession" @click="setRememberSession(!config.rememberSession)" />
            </SettingRow>

            <SettingRow label="Start projects set to start with Kova" :desc="launchProjectsDesc">
              <UiToggle
                label="Start projects set to start with Kova"
                :on="config.autoStartProjects !== false"
                @click="setAutoStartProjects(config.autoStartProjects === false)"
              />
            </SettingRow>
          </div>


          <div class="section-block">
            <h2 class="section-title">Window &amp; quit</h2>

            <SettingRow
              label="Keep running in the tray when the window closes"
              desc="Closing the window hides Kova in the system tray; projects and services keep running"
            >
              <UiToggle label="Keep running in the tray when the window closes" :on="config.minimizeToTray" @click="setMinimizeToTray(!config.minimizeToTray)" />
            </SettingRow>
            <SettingRow
              label="Notify me when something stops on its own"
              desc="A desktop notification when a project, one of its processes or a service stops without being asked, while the Kova window is hidden or in the background"
            >
              <UiToggle label="Notify me when something stops on its own" :on="config.notifications !== false" @click="setNotifications(config.notifications === false)" />
            </SettingRow>
            <SettingRow
              label="Stop services when Kova quits"
              desc="Quit Kova from the tray stops MySQL, Redis and the other services first. Data in the volumes is kept."
            >
              <UiToggle label="Stop services when Kova quits" :on="config.stopServicesOnQuit" @click="setStopServicesOnQuit(!config.stopServicesOnQuit)" />
            </SettingRow>
            <SettingRow label="Setup" desc="Check the container engine and mise again, step by step">
              <UiButton @click="setView('onboarding')">Run setup again</UiButton>
            </SettingRow>
          </div>


          <div class="section-block">
            <h2 class="section-title">Appearance</h2>
            <SettingRow label="Interface size" desc="Text and controls in every Kova window. Default matches the design.">
              <UiSegmented
                label="Interface size"
                :model-value="String(config.uiScale ?? 1)"
                :options="[{ value: '0.9', label: 'Compact' }, { value: '1', label: 'Default' }, { value: '1.1', label: 'Large' }]"
                @update:model-value="setUiScale(Number($event))"
              />
            </SettingRow>
          </div>

          <div class="section-block">
            <h2 class="section-title">Development tools</h2>
            <SettingRow label="Kova Editor" desc="Adds an Open in Kova Editor button to each project. Its options are in Editor.">
              <UiToggle label="Kova Editor" :on="editorSpike" @click="setEditorSpike(!editorSpike)" />
            </SettingRow>
            <SettingRow label="Dumps" desc="Catches dump() and dd() from PHP projects Kova runs and shows them in a Dumps tab. Restart running projects after changing this.">
              <UiToggle label="Dumps" :on="dumpsEnabled" @click="toggleDumps" />
            </SettingRow>
            <DefenderSetting />
          </div>

          </div>
          <div class="settings-col">
          <EngineSettings :state="engineSettings" />
          <CommandLineSettings :platform="platform" :integration="integration" />

          <ResetSettings />
          </div>
        </template>
        <ServiceSettings v-else-if="activeNav === 'services'" :state="serviceSettings" />
        <KovaEditorSettings v-else-if="activeNav === 'editor'" />
        <RuntimeSettings v-else-if="activeNav === 'php_node'" />
        <AboutSettings v-else-if="activeNav === 'about'" :version="version" :data-dir="dataDir" />
      </main>
    </div>
  </div>
</template>

<style scoped src="./Settings.css"></style>
<style scoped src="../components/settings/sections.css"></style>
