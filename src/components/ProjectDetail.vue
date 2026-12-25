<script setup lang="ts">
import { editorSpike, openEditor } from '@/editor/api'
import vscodeLogo from '@/assets/brand/vscode.svg'
// Panel detail project: kepala dengan status dan aksi, lalu tab Overview,
// Environment, Logs.
import { dbOpenWindow } from '@/database/api'
import { useToast } from '@/composables/useToast'
import { computed, defineAsyncComponent, onBeforeUnmount, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import PortOwnerBanner from '@/components/PortOwnerBanner.vue'
import OpenOutcomeCard from '@/components/OpenOutcomeCard.vue'
import RestartLimitCard from '@/components/RestartLimitCard.vue'
import { useOpenOutcome } from '@/composables/useOpenOutcome'
import UiButton from '@/components/ui/UiButton.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiMenu from '@/components/ui/UiMenu.vue'
import { tabPanelAttrs } from '@/utils/tabs'
import UiTabs from '@/components/ui/UiTabs.vue'
import StatusDot from '@/components/ui/StatusDot.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import UiChip from '@/components/ui/UiChip.vue'
import FrameworkChip from '@/components/FrameworkChip.vue'
import LogTail from '@/components/LogTail.vue'
import LaravelLogPanel from '@/components/LaravelLogPanel.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import DumpsPanel from '@/components/DumpsPanel.vue'
import ProfilePanel from '@/components/ProfilePanel.vue'
import MailPanel from '@/components/MailPanel.vue'
import RoutesPanel from '@/components/RoutesPanel.vue'
import QueuePanel from '@/components/QueuePanel.vue'
import ProcessesPanel from '@/components/ProcessesPanel.vue'
import DebugSection from '@/components/DebugSection.vue'
import SpeedSection from '@/components/SpeedSection.vue'
import RestartOnCrash from '@/components/RestartOnCrash.vue'
import { useEditorEntry } from '@/composables/useEditorEntry'
import DoctorSection from '@/components/DoctorSection.vue'
import { useProjectRuntime } from '@/composables/useProjectRuntime'
import { useProjectActions, canRun, missingReason } from '@/composables/useProjectActions'
import { wslLinuxPath } from '@/utils/wsl'
import type { Project } from '@/types/mise'
import ProjectEnvironment from './ProjectEnvironment.vue'
import { useProjectEnvironment } from '@/composables/useProjectEnvironment'
import { useProjectOverview } from '@/composables/useProjectOverview'
import { useProjectTabs } from '@/composables/useProjectTabs'

const ProjectDatabasePanel = defineAsyncComponent(() => import('@/components/ProjectDatabasePanel.vue'))

const props = defineProps<{ project: Project }>()

const runtime = useProjectRuntime()
const actions = useProjectActions()
const tab = actions.detailTab

const p = computed(() => props.project)
const state = computed(() => runtime.stateOf(p.value.id))
const info = computed(() => runtime.infoOf(p.value.id))
const busy = computed(() => !!actions.busy.value[p.value.id])
const error = computed(() => actions.errors.value[p.value.id] ?? '')
const up = computed(() => state.value === 'running' || state.value === 'unresponsive')
const startAgain = async () => ((await actions.start(p.value)) ? null : actions.errors.value[p.value.id] || 'the project did not start')
const outcome = computed(() => useOpenOutcome().outcomes.value[p.value.id] ?? null)

const {
  busyPort, portSuggestion, printedPort, usePort, openPrinted, buildFailed, buildStep, statusLine,
  runsInWsl, containerLabel, composeContainers, containerNetwork, tools, profile, profileServices,
  toggleRestartOnCrash, openingNow, openSteps, recent, last500, imageInfo, imageLine, inBuild,
  sourceLabel, toolLabel,
} = useProjectOverview(p)
const environment = useProjectEnvironment(p)
const { envs, activeName, activeChanges, defaultCount, terminalTitle, runningEnv, restartToApply } = environment
const {
  tabs, laravelProject, logSource, logSources, dumpsSupported, onDumpsStatus, mailTab, profileTab, profileArm,
  profileNext, laravelTools, showLaravelLog, selectTab,
} = useProjectTabs(p)

// Toast muncul di atas bar Open folder / Terminal / VS Code, bukan menutupinya.
const openBar = ref<HTMLElement | null>(null)
let liftRo: ResizeObserver | null = null
onMounted(() => {
  const set = () => document.documentElement.style.setProperty('--toast-lift', `${(openBar.value?.offsetHeight ?? 0) + 8}px`)
  set()
  liftRo = new ResizeObserver(set)
  if (openBar.value) liftRo.observe(openBar.value)
})
onBeforeUnmount(() => {
  liftRo?.disconnect()
  document.documentElement.style.removeProperty('--toast-lift')
})
/** Jendela Kova Editor untuk folder project ini. */
// S5: satu folder satu jendela. Bila jendela (sendiri atau grupnya) terbuka,
// tombolnya Show window dan Kova memfokuskan jendela itu.
const editorEntry = useEditorEntry()
const editorWindow = computed(() => editorEntry.windowFor(p.value.path))
async function openKovaEditor(): Promise<void> {
  try {
    await openEditor(p.value.path)
  } catch (err) {
    actions.setError(p.value.id, String(err))
  } finally {
    void editorEntry.refresh()
  }
}

async function openIn(target: 'folder' | 'terminal' | 'vscode'): Promise<void> {
  try {
    await invoke('project_open_in', { target, path: p.value.path, projectId: p.value.id })
  } catch (err) {
    actions.setError(p.value.id, String(err))
  }
}
const databasePanel = ref<InstanceType<typeof ProjectDatabasePanel> | null>(null)
const openingDatabase = ref(false)
async function launchDatabase(): Promise<void> {
  if (openingDatabase.value) return
  openingDatabase.value = true
  try {
    if (databasePanel.value?.hasTarget) await databasePanel.value.openDatabase()
    else await dbOpenWindow('project:' + p.value.id)
  } catch {
    useToast().show('Could not open Kova Database. Please try again.')
  } finally {
    openingDatabase.value = false
  }
}
</script>

<template>
  <div class="pd">
    <header class="pd-head">
      <div class="pd-titlerow">
        <div class="pd-title">
          <h2 class="pd-name">{{ p.name }}</h2>
          <StatusDot :state="state" :label="statusLine" />
        </div>
        <UiMenu :items="actions.menuItems(p)" :label="`More actions for ${p.name}`" @select="actions.onMenu(p, $event)" />
      </div>
      <div class="pd-actions">
        <template v-if="!p.path">
          <UiButton variant="accent" @click="actions.editingId.value = p.id">Choose folder</UiButton>
        </template>
        <template v-else-if="!canRun(p)">
          <UiButton variant="accent" @click="actions.editingId.value = p.id">Project settings</UiButton>
        </template>
        <template v-else-if="up">
          <UiButton variant="accent" :disabled="state === 'unresponsive'" :title="state === 'unresponsive' ? 'Waiting for the server to answer' : undefined" @click="actions.open(p)"><UiIcon name="external" />Open localhost:{{ p.port }}</UiButton>
          <UiButton :disabled="busy" @click="actions.stop(p)"><UiIcon name="stop" />Stop</UiButton>
          <UiButton :disabled="busy" @click="actions.restart(p)"><UiIcon name="restart" />Restart</UiButton>
        </template>
        <template v-else-if="openingNow">
          <UiButton disabled loading>Opening localhost:{{ p.port }}</UiButton>
          <UiButton @click="actions.cancelOpen(p)">Cancel</UiButton>
        </template>
        <template v-else-if="state === 'starting'">
          <UiButton disabled loading>Starting…</UiButton>
          <UiButton @click="actions.stop(p)"><UiIcon name="stop" />Stop</UiButton>
        </template>
        <template v-else>
          <UiButton variant="accent" :loading="busy" @click="actions.start(p)"><UiIcon v-if="!busy" name="play" />Start</UiButton>
          <UiButton :disabled="busy" title="Starts the project and its services first, then opens the browser when the port answers" @click="actions.open(p)"><UiIcon name="external" />Open localhost:{{ p.port }}</UiButton>
        </template>

      </div>
    </header>

    <UiTabs :model-value="tab" @update:model-value="selectTab" :tabs="tabs" label="Project details" id-base="pd" overflow="menu" />

    <div v-if="tab === 'overview'" class="pd-body" v-bind="tabPanelAttrs('pd', tab)">
      <section v-if="openingNow" class="pd-sopen" aria-live="polite" :aria-label="`Starting ${p.name} before opening`">
        <h3 class="pd-sopen-title">{{ openingNow.browse ? 'Before the page opens' : 'Starting for the copied URL' }}</h3>
        <ol class="pd-sopen-steps">
          <li v-for="(s, i) in openSteps" :key="i" :class="`pd-step pd-step--${s.state}`">
            <span class="pd-step-n" aria-hidden="true">{{ s.state === 'done' ? '✓' : i + 1 }}</span>
            <span class="pd-step-tx">{{ s.label }}<span class="pd-step-d">{{ s.detail }}</span></span>
            <span class="sr-only">{{ s.state === 'done' ? 'done' : s.state === 'now' ? 'in progress' : 'waiting' }}</span>
          </li>
        </ol>
        <p class="pd-sopen-note">Cancel stops the dev server started for this Open. Services stay on.</p>
      </section>
      <RestartLimitCard kind="project" :id="p.id" :running="state === 'running'" :start="startAgain" @log="actions.viewLog(p)" />
      <OpenOutcomeCard
        v-if="outcome && !openingNow"
        :project="p"
        :outcome="outcome"
        :services="p.startServices ? profileServices.map((x) => x.name) : []"
      />
      <PortOwnerBanner
        v-if="busyPort"
        :key="busyPort"
        :port="busyPort"
        :subject="p.name"
        :suggestion="portSuggestion"
        :suggestion-label="portSuggestion ? `Use ${portSuggestion} and start` : undefined"
        @use-port="usePort"
        @stopped="actions.start(p)"
      />
      <UiBanner v-else-if="error && !outcome" tone="err" :title="`Something went wrong with ${p.name}`">{{ error }}</UiBanner>
      <UiBanner v-else-if="buildFailed" tone="err" title="The image did not build">
        <span v-if="buildStep">{{ buildStep[0].toUpperCase() + buildStep.slice(1) }}: </span><code v-if="info?.lastLine" class="pd-lastline">{{ info.lastLine }}</code>
        <template #actions>
          <UiButton @click="actions.viewLog(p)">View log</UiButton>
          <UiButton @click="openIn('vscode')">Open in VS Code</UiButton>
          <UiButton variant="accent" :loading="busy" @click="actions.start(p)">Retry</UiButton>
        </template>
      </UiBanner>
      <UiBanner
        v-else-if="state === 'exited' && !outcome"
        tone="err"
        :title="info?.exitCode != null ? `Stopped with exit code ${info.exitCode}` : 'Stopped'"
      >
        <code v-if="info?.lastLine" class="pd-lastline">{{ info.lastLine }}</code>
        <template #actions>
          <UiButton @click="actions.viewLog(p)">View log</UiButton>
          <UiButton @click="tab = 'env'">Environment</UiButton>
          <UiButton variant="accent" :loading="busy" @click="actions.start(p)">Start again</UiButton>
        </template>
      </UiBanner>
      <UiBanner v-else-if="state === 'unresponsive' && printedPort" tone="warn" :title="`Nothing answers on :${p.port}`">
        The app printed <code class="pd-mono">http://localhost:{{ printedPort }}/</code>. Its command probably ignores the port Kova sets.
        <template #actions>
          <UiButton variant="accent" :loading="busy" @click="usePort(printedPort)">Use {{ printedPort }} for {{ p.name }}</UiButton>
          <UiButton @click="openPrinted"><UiIcon name="external" />Open localhost:{{ printedPort }}</UiButton>
          <UiButton @click="actions.viewLog(p)">View log</UiButton>
        </template>
      </UiBanner>
      <UiBanner v-else-if="state === 'unresponsive'" tone="warn" :title="`Running, but nothing answers on :${p.port}`">
        Still checking; this changes to Running as soon as the app answers. If it listens on another port, add {port} to the command.
        <template #actions>
          <UiButton @click="actions.editingId.value = p.id">Edit command</UiButton>
          <UiButton @click="actions.viewLog(p)">View log</UiButton>
        </template>
      </UiBanner>
      <p v-if="!canRun(p)" class="pd-note">{{ missingReason(p) }}</p>

      <dl class="pd-grid">
        <dt>Type</dt>
        <dd><FrameworkChip v-if="p.kind" :kind="p.kind" /><template v-else>Not detected</template></dd>
        <dt>Command</dt>
        <dd class="pd-mono pd-wrap">{{ containerLabel ? (p.runMode === 'compose' ? 'docker compose up --build' : 'build + run') : p.command || 'No command set' }}</dd>
        <dt>Port</dt>
        <dd class="pd-mono">{{ (p.port ?? 0) > 0 ? `localhost:${p.port}` : 'Not set' }}</dd>
        <dt>Folder</dt>
        <dd class="pd-mono pd-wrap pd-muted">{{ p.path || 'Not chosen yet' }}</dd>
        <template v-if="containerLabel">
          <dt>Runs in</dt>
          <dd>{{ containerLabel }}</dd>
          <dt>Network</dt>
          <dd class="pd-dim">{{ containerNetwork }}</dd>
        </template>
        <template v-if="p.runMode === 'dockerfile' && !inBuild">
          <dt>Image</dt>
          <dd :class="imageInfo ? 'pd-mono' : 'pd-dim'">{{ imageLine }}</dd>
        </template>
        <template v-if="p.runMode === 'compose' && p.container?.composeService">
          <dt>Answers on</dt>
          <dd><span class="pd-mono">{{ p.container.composeService }}</span> <span class="pd-dim">· localhost:{{ p.port }}</span></dd>
        </template>
        <template v-if="composeContainers.length">
          <dt>Containers</dt>
          <dd>
            <ul class="pd-containers">
              <li v-for="c in composeContainers" :key="c.service">
                <span class="pd-mono">{{ c.service }}</span>
                <span v-if="c.ports.length" class="pd-mono pd-dim">:{{ c.ports.join(', :') }}</span>
                <span :class="c.state === 'running' ? 'pd-ok' : 'pd-dim'">{{ c.state }}</span>
              </li>
            </ul>
          </dd>
        </template>
        <template v-else-if="runsInWsl">
          <dt>Runs in</dt>
          <dd>WSL · {{ runsInWsl }} <span class="pd-mono pd-muted">{{ wslLinuxPath(p.path) }}</span></dd>
        </template>
        <template v-if="!envs.length">
          <dt>Environment</dt>
          <dd class="pd-dim">{{ defaultCount ? `Default · ${defaultCount} ${defaultCount === 1 ? 'variable' : 'variables'}` : 'No variables' }}</dd>
        </template>
        <template v-else>
          <dt>Environment</dt>
          <dd class="pd-rt">
            <UiChip tone="accent">{{ activeName || 'Default' }}</UiChip>
            <span v-if="activeName && !restartToApply" class="pd-dim">{{ activeChanges }}</span>
            <span v-if="restartToApply" class="pd-dim">running with {{ runningEnv || 'Default' }} · restart to apply</span>
          </dd>
        </template>
        <template v-if="tools === null">
          <dt>Runtime</dt>
          <dd class="pd-dim">Checking…</dd>
        </template>
        <template v-else-if="tools.length === 0">
          <dt>Runtime</dt>
          <dd class="pd-dim">No versions set by mise for this folder.</dd>
        </template>
        <template v-else>
          <template v-for="t in tools" :key="t.tool">
            <dt>{{ toolLabel(t) }}</dt>
            <dd class="pd-rt">
              <span class="pd-mono">{{ t.version }}</span>
              <UiChip v-if="sourceLabel(t)">{{ sourceLabel(t) }}</UiChip>
              <UiChip v-if="!t.installed" tone="warn">not installed</UiChip>
            </dd>
          </template>
        </template>
      </dl>

      <section class="pd-sec">
        <h3 class="pd-label">Services{{ profile ? ` · profile ${profile.name}` : '' }}</h3>
        <p v-if="!profile" class="pd-dim">No service profile. Pick one in Project settings.</p>
        <p v-else-if="profileServices.length === 0" class="pd-dim">This profile has no services.</p>
        <ul v-else class="pd-chips">
          <li v-for="s in profileServices" :key="s.id">
            <UiChip><StatusDot :state="s.state" />{{ s.name }}</UiChip>
          </li>
        </ul>
      </section>

      <section class="pd-sec">
        <h3 class="pd-label">Recent output</h3>
        <LogTail v-if="recent.length" :lines="recent" :show-source="false" max-height="180px" />
        <p v-else class="pd-dim">No output yet. Start the project to see it here.</p>
      </section>

      <DoctorSection v-if="p.path" :project="p" @logs="tab = 'logs'" @environment="tab = 'env'" />

      <ProcessesPanel v-if="!p.runMode || p.runMode === 'command'" :project="p" />

      <RestartOnCrash
        v-if="p.path"
        :on="p.restartOnCrash !== false"
        :subject="p.name"
        detail="If the dev server stops by itself after it answered, Kova starts it again, up to 3 times in 5 minutes. Each restart is in Logs."
        @toggle="toggleRestartOnCrash"
      />
      <SpeedSection v-if="p.path" :project="p" :running="up" />
      <DebugSection v-if="p.path" :project="p" :running="up" />
    </div>

    <div v-else-if="tab === 'env'" class="pd-body" v-bind="tabPanelAttrs('pd', tab)">
      <ProjectEnvironment :p="p" :form="environment" />
    </div>

    <div v-else-if="tab === 'database' && p.path" class="pd-body" v-bind="tabPanelAttrs('pd', tab)">
      <ProjectDatabasePanel ref="databasePanel" :key="p.id" :project="p"
        @environment="selectTab('env')" @inspector="selectTab('dumps')" />
    </div>
    <div v-else-if="tab === 'dumps' && dumpsSupported" class="pd-body" v-bind="tabPanelAttrs('pd', tab)">
      <DumpsPanel :project="p" :running="up" :profile="profileTab" @status="onDumpsStatus" @profile="profileNext" />
    </div>

    <div v-else-if="tab === 'profile' && profileTab" class="pd-body" v-bind="tabPanelAttrs('pd', tab)">
      <ProfilePanel :project="p" :running="up" :arm-request="profileArm" @restart="actions.restart(p)" @arm-handled="profileArm = false" />
    </div>

    <div v-else-if="tab === 'routes' && laravelTools" class="pd-body" v-bind="tabPanelAttrs('pd', tab)">
      <RoutesPanel :project="p" @laravel-log="showLaravelLog" />
    </div>

    <div v-else-if="tab === 'queue' && laravelTools" class="pd-body" v-bind="tabPanelAttrs('pd', tab)">
      <QueuePanel :project="p" @laravel-log="showLaravelLog" @env="tab = 'env'" />
    </div>

    <div v-else-if="tab === 'mail' && mailTab" class="pd-body" v-bind="tabPanelAttrs('pd', tab)">
      <MailPanel :project="p" :running="up" />
    </div>

    <div v-else class="pd-body" v-bind="tabPanelAttrs('pd', tab)">
      <UiSegmented v-if="laravelProject" v-model="logSource" :options="logSources" label="Log source" />
      <LaravelLogPanel v-if="laravelProject && logSource === 'laravel'" :project="p" />
      <template v-else>
        <LogTail v-if="last500.length" :lines="last500" :show-source="false" max-height="calc(100vh - 300px)" />
        <p v-else class="pd-dim">No output yet in this session.</p>
        <div class="pd-env-actions">
          <span class="pd-dim">Last 500 lines</span>
          <UiButton @click="actions.viewLog(p)">Open in Logs</UiButton>
        </div>
      </template>
    </div>

    <!-- Selalu di bawah panel, untuk semua tab. -->
    <div ref="openBar" class="pd-open">
      <UiButton :disabled="!p.path" title="Open folder" @click="openIn('folder')"><UiIcon name="folder" /><span class="pd-open-label">Open folder</span></UiButton>
      <UiButton :disabled="!p.path" :title="terminalTitle" @click="openIn('terminal')"><UiIcon name="terminal" /><span class="pd-open-label">Terminal here</span></UiButton>
      <UiButton :disabled="!p.path" title="Open in VS Code" @click="openIn('vscode')"><img class="pd-brand" :src="vscodeLogo" width="14" height="14" alt="" /><span class="pd-open-label">Open in VS Code</span></UiButton>
      <UiButton
        v-if="editorSpike"
        :disabled="!p.path"
        :title="editorWindow ? (editorWindow.single ? 'Kova Editor is open for this folder; bring it to the front' : `Open in the ${editorWindow.name} window`) : 'Open in Kova Editor'"
        @click="openKovaEditor"
      ><UiIcon name="edit" /><span class="pd-open-label">{{ editorWindow ? 'Show window' : 'Kova Editor' }}</span></UiButton>
      <UiButton :disabled="!p.path || openingDatabase" title="Open in Kova Database" aria-label="Open in Kova Database" @click="launchDatabase"><UiIcon name="database" /><span class="pd-open-label">Database</span></UiButton>
    </div>
  </div>
</template>

<style scoped src="./ProjectDetail.css"></style>
