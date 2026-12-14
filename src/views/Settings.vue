<script setup lang="ts">
import UiButton from '@/components/ui/UiButton.vue'
import UiToggle from '@/components/ui/UiToggle.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import { useToast } from '@/composables/useToast'
import { ref, computed, inject, onMounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getVersion } from '@tauri-apps/api/app'
import { appDataDir } from '@tauri-apps/api/path'
import { useVersionContext } from '@/composables/useVersionContext'
import { SetViewKey } from '@/types/navigation'
import { useConfig } from '@/composables/useConfig'
import ResetSettings from '@/components/settings/ResetSettings.vue'
import SettingRow from '@/components/SettingRow.vue'
import UiModal from '@/components/ui/UiModal.vue'
import UiStatusNotice from '@/components/ui/UiStatusNotice.vue'
import { editorSpike, setEditorSpike } from '@/editor/api'
import KovaEditorSettings from '@/editor/EditorSettings.vue'
import { dumpsEnabled, loadDumpsEnabled, setDumpsEnabled } from '@/composables/useDumps'
import DefenderSetting from '@/components/DefenderSetting.vue'
import type { EnginePreference } from '@/types/prereq'
import { useServiceSettings } from '@/composables/useServiceSettings'
import { useEngineSettings } from '@/composables/useEngineSettings'
import { useSystemIntegration } from '@/composables/useSystemIntegration'
import ServiceSettings from '@/components/settings/ServiceSettings.vue'
import AboutSettings from '@/components/settings/AboutSettings.vue'
import RuntimeSettings from '@/components/settings/RuntimeSettings.vue'

type SettingsNav = 'general' | 'services' | 'sites' | 'php_node' | 'about'

const setView = inject(SetViewKey)!

const {
  config,
  loaded,
  load,
  setAutoStart,
  setAutoStartProjects,
  setRememberSession,
  setMinimizeToTray,
  setNotifications,
  setUiScale,
  setStopServicesOnQuit,
} = useConfig()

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
const {
  composePath, engineInfo, checkingEngine, switchingEngine, platform, engineRunning,
  activeEngineLabel, ENGINE_OPTIONS, fetchComposePath, checkEngine, engineCheckedText,
  suggestWslc, pendingEngine, servicesRunning, requestEngine, confirmEngine,
} = useEngineSettings()
const {
  autostartOn, autostartBusy, autostartError, toggleAutostart,
  cli, cliBusy, cliError, cliDesc, installCli, checkWindowsCli,
  winCli, winCliBusy, winCliError, winCliDesc, reinstallWinCli,
} = useSystemIntegration()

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
          class="snav-item"
          :class="{ 'snav-item--active': activeNav === 'about' }"
          :aria-current="activeNav === 'about' ? 'page' : undefined"
          @click="activeNav = 'about'"
        >About</button>
      </nav>

      <main class="settings-content" :class="{ 'settings-content--cards': props.mode === 'settings' }">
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
            <p v-if="autostartError" class="settings-error">{{ autostartError }}</p>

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

          </div>
          <div class="settings-col">
          <div class="section-block">
            <h2 class="section-title">Development tools</h2>
            <SettingRow label="Kova Editor" desc="Adds an Open in Kova Editor button to each project.">
              <UiToggle label="Kova Editor" :on="editorSpike" @click="setEditorSpike(!editorSpike)" />
            </SettingRow>
            <SettingRow label="Dumps" desc="Catches dump() and dd() from PHP projects Kova runs and shows them in a Dumps tab. Restart running projects after changing this.">
              <UiToggle label="Dumps" :on="dumpsEnabled" @click="toggleDumps" />
            </SettingRow>
            <DefenderSetting />
          </div>

          <div v-if="editorSpike" class="section-block">
            <h2 class="section-title">Editor</h2>
            <KovaEditorSettings />
          </div>

          <div class="section-block">
            <h2 class="section-title">Container engine</h2>

            <SettingRow
              v-if="platform === 'windows'"
              label="Engine"
              desc="Auto uses WSL containers, unless Docker still holds your Kova containers"
            >
              <UiSegmented
                label="Container engine"
                :model-value="config.containerRuntime"
                :options="ENGINE_OPTIONS.map((o) => ({ value: o.value, label: o.label, disabled: switchingEngine }))"
                @update:model-value="requestEngine($event as EnginePreference)"
              />
            </SettingRow>

            <SettingRow
              label="Status"
              :desc="engineInfo?.engine_version ? `${activeEngineLabel} v${engineInfo.engine_version}` : activeEngineLabel"
            >
              <span
                class="status-pill"
                :class="engineRunning === true ? 'status-pill--green' : 'status-pill--red'"
              >
                <span class="status-dot"></span>
                <span v-if="engineRunning === true">Running</span>
                <span v-else-if="engineRunning === false">
                  {{ engineInfo?.engine_problem === 'permission' ? 'No access' : engineInfo?.engine_installed ? 'Stopped' : 'Not installed' }}
                </span>
                <span v-else>Checking…</span>
              </span>
              <span v-if="engineCheckedText && !checkingEngine" class="engine-checked">{{ engineCheckedText }}</span>
              <UiButton :loading="checkingEngine" @click="checkEngine">{{ checkingEngine ? 'Checking…' : 'Check again' }}</UiButton>
            </SettingRow>

            <UiStatusNotice
              v-if="suggestWslc"
              class="engine-suggest"
              tone="info"
              title="WSL containers are available on this PC"
              detail="They run your services without Docker Desktop. Your databases stay in Docker's volumes: dump them to a .sql file first, then use Restore database (Services → Connect → Data) after switching."
            >
              <template #actions>
                <UiButton variant="primary" :disabled="switchingEngine" @click="requestEngine('wslc')">Use WSL containers</UiButton>
              </template>
            </UiStatusNotice>

            <SettingRow v-if="platform === 'windows'" label="WSL version" desc="Built-in containers need WSL 3.0.1 or newer">
              <span class="setting-value-mono">{{ engineInfo?.wsl_version ?? 'Unknown' }}</span>
            </SettingRow>

            <SettingRow
              v-if="engineInfo?.engine !== 'wslc'"
              label="Docker Compose file path"
              desc="Path to generated compose file"
            >
              <span class="setting-value-mono">{{ composePath || 'Not created yet' }}</span>
            </SettingRow>

            <!-- Masalah Docker yang bisa diperbaiki pengguna. -->
            <p v-if="engineInfo?.engine === 'docker' && engineInfo.engine_problem === 'permission'" class="section-hint section-hint--note restore-error">
              Permission denied on the Docker socket. Add your user to the docker group with
              <code>sudo usermod -aG docker $USER</code>, then log out and back in.
            </p>
            <p v-else-if="engineInfo?.engine === 'docker' && engineInfo.engine_problem === 'compose'" class="section-hint section-hint--note restore-error">
              Docker Compose v2 is missing, so services cannot start. Install the docker-compose-plugin package
              (Debian/Ubuntu: <code>sudo apt install docker-compose-plugin</code>).
            </p>
            <p v-if="engineInfo?.engine === 'wslc'" class="section-hint section-hint--note">
              WSL containers keep their own images and volumes, separate from Docker Desktop.
              Databases created under Docker will not appear here until you restore them.
              <template v-if="engineInfo?.elevated">
                Kova is running as Administrator, which uses a separate WSL container session.
              </template>
            </p>
          </div>


          <div v-if="platform === 'windows'" class="section-block">
            <h2 class="section-title">Command line</h2>
            <SettingRow label="kova command" :desc="winCliDesc">
              <UiButton :loading="winCliBusy" :disabled="winCliBusy || !winCli" @click="reinstallWinCli">
                {{ winCli && !winCli.onPath ? 'Add to PATH' : 'Reinstall' }}
              </UiButton>
            </SettingRow>
            <p class="settings-note settings-note--inline">
              Commands: <code>kova up</code>, <code>down</code>, <code>status</code>, <code>logs</code>, <code>shell</code>, <code>restore</code>.
              <code>kova help</code> in a new terminal lists them all.
            </p>
            <p v-if="winCliError" class="settings-error">{{ winCliError }}</p>
          </div>

          <div v-else-if="cli?.supported" class="section-block">
            <h2 class="section-title">Command line</h2>

            <SettingRow label="kova command" :desc="cliDesc">
              <UiButton :loading="cliBusy" :disabled="cliBusy || (cli.installed && !cli.outdated)" @click="installCli">
                {{ cli.installed ? (cli.outdated ? 'Update' : 'Installed') : 'Install' }}
              </UiButton>
            </SettingRow>
            <p v-if="cli.installed && !cli.onPath" class="settings-note">
              The folder is not on your PATH yet. Add this line to your shell profile, then open a new terminal:
              <code>export PATH="$HOME/.local/bin:$PATH"</code>
            </p>
            <p v-if="cliError" class="settings-error">{{ cliError }}</p>
          </div>

          <ResetSettings />
          </div>
        </template>
        <ServiceSettings v-else-if="activeNav === 'services'" :state="serviceSettings" />
        <RuntimeSettings v-else-if="activeNav === 'php_node'" />
        <AboutSettings v-else-if="activeNav === 'about'" :version="version" :data-dir="dataDir" />
      </main>
    </div>

    <UiModal
      :open="!!pendingEngine"
      :title="pendingEngine ? `Switch to ${ENGINE_OPTIONS.find((o) => o.value === pendingEngine)?.label}?` : ''"
      size="sm"
      @close="pendingEngine = null"
    >
      <p class="engine-confirm">
        <template v-if="servicesRunning > 0">{{ servicesRunning }} running {{ servicesRunning === 1 ? 'service stays' : 'services stay' }} on the current engine; stop {{ servicesRunning === 1 ? 'it' : 'them' }} first and start {{ servicesRunning === 1 ? 'it' : 'them' }} again after the switch. </template>
        WSL containers and Docker keep separate data, so databases from one engine are not visible on the other. Use Restore database to move them.
      </p>
      <template #footer>
        <UiButton size="md" data-autofocus @click="pendingEngine = null">Cancel</UiButton>
        <UiButton variant="primary" size="md" @click="confirmEngine">Switch engine</UiButton>
      </template>
    </UiModal>
  </div>
</template>

<style scoped src="./Settings.css"></style>
<style scoped src="../components/settings/sections.css"></style>
