<script setup lang="ts">
// Onboarding tiga langkah dalam satu kartu ringkas: Engine, Runtimes, First
// project. Langkah Engine menampilkan WSL containers dan Docker berdampingan
// dengan hasil pemeriksaannya, plus pilihan engine (WSL containers / Docker /
// Auto). Langkah Runtimes memasang mise dengan log dan state gagalnya sendiri.
import UiButton from '@/components/ui/UiButton.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiChip from '@/components/ui/UiChip.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import { inject, computed, ref } from 'vue'
import { useSetupMise } from '@/composables/useSetupMise'
import { SetViewKey } from '../types/navigation'
import { useConfig } from '@/composables/useConfig'
import KovaMark from '@/components/shell/KovaMark.vue'
import AddProjectForm from '@/components/AddProjectForm.vue'
import { open as openFolderDialog } from '@tauri-apps/plugin-dialog'
import { useSetupEngine } from '@/composables/useSetupEngine'

const setView = inject(SetViewKey)!
const { config: cfg, markOnboarded } = useConfig()
const engine = useSetupEngine()
const {
  status, checking, startingEngine, startEngineError, canContinue, engineInstalledButNotRunning,
  check, startEngine, isWslc, isWindows, isLinux, switching, useEngine, openUrl, copy,
  WSL_RELEASES_URL, ENGINE_OPTIONS, enginePref, onEnginePref, engineRows, wslTooOld, wslTooOldTitle,
  dockerProblem, DOCKER_GROUP_CMD, COMPOSE_CMD, COMPOSE_DOCS_URL, dockerMissing, dockerInstallUrl,
  showElevatedWarning,
} = engine

const {
  miseTitle, miseText, misePhase, miseInstallCmd, miseLog, wingetProgress,
  wingetMissing, miseInstallErr, installMise, miseManual,
} = useSetupMise(engine)

// Langkah 3: project pertama
const step = ref<1 | 2 | 3>(1)
const steps = [
  { n: 1, label: 'Engine' },
  { n: 2, label: 'Runtimes' },
  { n: 3, label: 'First project' },
] as const

const hasProjects = computed(() => cfg.value.projects.length > 0)
const firstPath = ref('')
const firstForm = ref<InstanceType<typeof AddProjectForm> | null>(null)
const pickErr = ref('')

const finishing = ref(false)
const finishError = ref('')

async function finish(): Promise<void> {
  if (finishing.value) return
  finishing.value = true
  finishError.value = ''
  try {
    await markOnboarded()
    setView('projects')
  } catch (error) {
    finishError.value = String(error) || 'Check that Kova can write to its settings folder.'
  } finally {
    finishing.value = false
  }
}

function afterRuntimes(): void {
  if (hasProjects.value) finish()
  else step.value = 3
}

async function chooseFirstFolder(): Promise<void> {
  pickErr.value = ''
  try {
    const picked = await openFolderDialog({ directory: true, multiple: false, title: 'Choose your first project folder' })
    if (typeof picked === 'string') firstPath.value = picked
  } catch (err) {
    pickErr.value = String(err)
  }
}

async function addFirst(start: boolean): Promise<void> {
  const p = await firstForm.value?.save(start)
  if (p) await finish()
}
</script>

<template>
  <div class="ob-viewport">
    <div class="ob-main">
      <section class="ob-card" aria-labelledby="ob-title">
        <header class="ob-head">
          <KovaMark :size="20" />
          <h1 id="ob-title" class="ob-brand">Welcome to Kova</h1>
          <span class="ob-sp"></span>
          <ol class="ob-steps" aria-label="Setup steps">
            <template v-for="(st, i) in steps" :key="st.n">
              <li
                class="ob-step"
                :class="{ 'ob-step--on': step === st.n, 'ob-step--done': step > st.n }"
                :aria-current="step === st.n ? 'step' : undefined"
              >
                <span class="ob-step__n">{{ step > st.n ? '✓' : st.n }}</span>{{ st.label }}
              </li>
              <li v-if="i < steps.length - 1" class="ob-step__ln" aria-hidden="true"></li>
            </template>
          </ol>
        </header>

        <UiBanner v-if="finishing" tone="pending" title="Saving setup…" />
        <UiBanner v-else-if="finishError" tone="err" title="Could not save setup">
          {{ finishError }}
          <template #actions>
            <UiButton variant="primary" @click="finish">Retry</UiButton>
          </template>
        </UiBanner>

        <!-- Langkah 1: engine -->
        <template v-else-if="step === 1">
          <div class="ob-intro">
            <h2 class="ob-title">Choose where services run</h2>
            <p class="ob-text">MySQL, Redis and the other services run in containers. Kova checks what this PC has.</p>
          </div>

          <ul class="ob-rows" :aria-busy="status === null" aria-label="Container engines">
            <li v-for="r in engineRows" :key="r.id" class="ob-row" :class="{ 'ob-row--use': r.inUse }">
              <span class="ob-row__ico" aria-hidden="true">
                <span v-if="r.state === 'checking'" class="ob-spinner ob-spinner--amber"></span>
                <svg v-else-if="r.state === 'ok'" class="ob-i ob-i--ok" viewBox="0 0 16 16"><path d="M3.5 8.5l3 3 6-7" /></svg>
                <svg v-else-if="r.state === 'warn'" class="ob-i ob-i--warn" viewBox="0 0 16 16"><path d="M8 2.5L14 13H2zM8 7v2.5M8 11.2h.01" /></svg>
                <span v-else class="ob-ring"></span>
              </span>
              <span class="ob-row__lbl">
                <b>{{ r.name }}</b>
                <span>{{ r.text }}</span>
              </span>
              <UiChip v-if="r.inUse && status" tone="neutral">in use</UiChip>
              <UiChip v-if="r.recommended" tone="accent">recommended on Windows</UiChip>
            </li>
          </ul>

          <UiBanner v-if="wslTooOld" tone="warn" :title="wslTooOldTitle">
            Update WSL, then check again. Nothing else on this PC changes.
            <code class="ob-code">wsl --update</code>
            <template #actions>
              <UiButton @click="copy('wsl --update')">Copy</UiButton>
              <UiButton variant="quiet" @click="openUrl(WSL_RELEASES_URL)">WSL releases ↗</UiButton>
            </template>
          </UiBanner>

          <UiBanner v-else-if="dockerMissing" tone="info" title="Docker is not installed">
            <template v-if="isWindows && status?.wslc_available">WSL containers are on this PC and run your services without Docker Desktop.</template>
            <template v-else-if="isLinux">Install Docker Engine, then check again.</template>
            <template v-else>Install Docker Desktop, then check again.</template>
            <template #actions>
              <UiButton v-if="isWindows && status?.wslc_available" variant="accent" :disabled="switching" @click="useEngine('wslc')">Use WSL containers</UiButton>
              <UiButton variant="quiet" @click="openUrl(dockerInstallUrl)">{{ isLinux ? 'Docker Engine ↗' : 'Docker Desktop ↗' }}</UiButton>
            </template>
          </UiBanner>

          <UiBanner
            v-else-if="dockerProblem === 'permission'"
            tone="warn"
            title="Docker is running, but Kova is not allowed to use it"
          >
            Your user is not in the docker group, so the Docker socket refuses the connection. Add it, then log out and back in
            (or restart) and check again.
            <code class="ob-code">{{ DOCKER_GROUP_CMD }}</code>
            <template #actions>
              <UiButton @click="copy(DOCKER_GROUP_CMD)">Copy</UiButton>
            </template>
          </UiBanner>

          <UiBanner
            v-else-if="dockerProblem === 'compose'"
            tone="warn"
            title="Docker Compose v2 is missing"
          >
            Kova starts services with docker compose. Install the Compose plugin, then check again. On Debian and Ubuntu:
            <code class="ob-code">{{ COMPOSE_CMD }}</code>
            <template #actions>
              <UiButton @click="copy(COMPOSE_CMD)">Copy</UiButton>
              <UiButton variant="quiet" @click="openUrl(COMPOSE_DOCS_URL)">Install guide ↗</UiButton>
            </template>
          </UiBanner>

          <UiBanner
            v-else-if="engineInstalledButNotRunning && isLinux"
            tone="warn"
            title="Docker is installed but not running"
          >
            Start it, then check again.
            <code class="ob-code">sudo systemctl start docker</code>
            <template #actions>
              <UiButton @click="copy('sudo systemctl start docker')">Copy</UiButton>
            </template>
          </UiBanner>

          <UiBanner
            v-else-if="engineInstalledButNotRunning"
            tone="warn"
            :title="isWslc ? 'WSL containers are installed but not responding' : 'Docker is installed but not running'"
          >
            {{ isWslc ? 'The WSL session can take a few seconds to start.' : 'Start Docker Desktop, then check again.' }}
            <template #actions>
              <UiButton variant="accent" :loading="startingEngine" @click="startEngine">
                {{ isWslc ? (startingEngine ? 'Connecting…' : 'Retry WSL containers') : (startingEngine ? 'Starting Docker…' : 'Start Docker') }}
              </UiButton>
              <UiButton v-if="!isWslc && isWindows && status?.wslc_available" variant="quiet" :disabled="switching" @click="useEngine('wslc')">
                Use WSL containers instead
              </UiButton>
            </template>
          </UiBanner>

          <UiBanner v-if="showElevatedWarning" tone="warn" title="Kova is running as Administrator">
            WSL containers keep a separate session per elevation, so containers created from a normal window will not
            appear here. Restart Kova without "Run as administrator".
          </UiBanner>

          <UiBanner v-if="startEngineError && !isLinux" tone="err" title="The engine did not start">
            {{ startEngineError }}
          </UiBanner>

          <div class="ob-foot">
            <template v-if="isWindows">
              <span class="ob-label">Engine</span>
              <UiSegmented
                :model-value="enginePref"
                :options="ENGINE_OPTIONS.map((o) => ({ ...o, disabled: switching }))"
                label="Container engine"
                @update:model-value="onEnginePref"
              />
            </template>
            <span class="ob-sp"></span>
            <UiButton variant="quiet" size="md" :loading="checking && status !== null" :disabled="checking" @click="check">
              Check again
            </UiButton>
            <UiButton variant="primary" size="md" :disabled="!canContinue" @click="step = 2">Continue</UiButton>
          </div>
        </template>

        <!-- Langkah 2: mise -->
        <template v-else-if="step === 2">
          <div class="ob-intro">
            <h2 class="ob-title">{{ miseTitle }}</h2>
            <p class="ob-text">{{ miseText }}</p>
          </div>

          <div v-if="misePhase === 'manual'" class="ob-out">
            <div class="ob-ol ob-ol--cmd">
              <span class="ob-ol__x">{{ miseInstallCmd }}</span>
              <UiButton variant="quiet" @click="copy(miseInstallCmd)">Copy</UiButton>
            </div>
          </div>

          <div v-if="miseLog.length > 0" ref="outEl" class="ob-out" tabindex="0" aria-label="winget output">
            <div v-for="(l, i) in miseLog" :key="i" class="ob-ol" :class="{ 'ob-ol--cmd': l.cmd }"><span class="ob-ol__x">{{ l.x }}</span></div>
          </div>

          <div v-if="misePhase === 'running'" class="ob-progw">
            <div class="ob-prog" role="progressbar" aria-label="Installing mise" :aria-valuetext="wingetProgress || undefined"><span></span></div>
            <span v-if="wingetProgress" class="ob-text ob-text--faint ob-mono">{{ wingetProgress }}</span>
          </div>

          <UiBanner
            v-if="misePhase === 'failed'"
            tone="err"
            :title="wingetMissing ? 'winget isn\'t available on this PC' : 'mise was not installed'"
          >
            <template v-if="wingetMissing">Install mise yourself with one of the commands on mise.jdx.dev, then press Check again.</template>
            <template v-else>{{ miseInstallErr }}</template>
            <template #actions>
              <UiButton variant="quiet" @click="openUrl('https://mise.jdx.dev/getting-started.html')">mise.jdx.dev ↗</UiButton>
            </template>
          </UiBanner>

          <div class="ob-foot">
            <template v-if="misePhase === 'ask'">
              <UiButton variant="primary" size="md" @click="installMise">Install mise</UiButton>
              <UiButton variant="quiet" size="md" @click="miseManual = true">I'll install it myself</UiButton>
            </template>
            <UiButton v-else-if="misePhase === 'running'" variant="primary" size="md" loading disabled>Installing…</UiButton>
            <template v-else-if="misePhase === 'failed' || misePhase === 'manual'">
              <UiButton variant="primary" size="md" :loading="checking" @click="check">Check again</UiButton>
              <UiButton variant="quiet" size="md" @click="afterRuntimes">Skip for now</UiButton>
            </template>
            <span class="ob-sp"></span>
            <UiButton variant="quiet" size="md" @click="step = 1">Back</UiButton>
            <UiButton v-if="misePhase === 'done'" variant="primary" size="md" @click="afterRuntimes">Continue</UiButton>
          </div>
        </template>

        <!-- Langkah 3: project pertama -->
        <template v-else>
          <div class="ob-intro">
            <h2 class="ob-title">Add your first project</h2>
            <p v-if="!firstPath" class="ob-text">Pick a folder. Kova detects how to run it and gives it a fixed localhost port.</p>
          </div>

          <div v-if="!firstPath" class="ob-drop">
            <span class="ob-text ob-text--faint">Laravel, WordPress, PHP, Django, FastAPI, Flask, Vite, Next, Nuxt, Angular, Node, Go</span>
            <UiButton variant="primary" size="md" @click="chooseFirstFolder">Choose folder</UiButton>
          </div>
          <UiBanner v-if="pickErr" tone="err" title="The folder could not be opened">{{ pickErr }}</UiBanner>
          <AddProjectForm v-if="firstPath" ref="firstForm" :key="firstPath" :path="firstPath" compact />

          <div class="ob-foot">
            <UiButton variant="quiet" size="md" :disabled="firstForm?.saving" @click="firstPath ? (firstPath = '') : (step = 2)">Back</UiButton>
            <span class="ob-sp"></span>
            <UiButton v-if="!firstPath" variant="quiet" size="md" @click="finish">Skip for now</UiButton>
            <template v-else>
              <UiButton size="md" :disabled="!firstForm?.ready || firstForm?.saving" @click="addFirst(false)">Add</UiButton>
              <UiButton
                variant="primary"
                size="md"
                :disabled="!firstForm?.ready || !firstForm?.canStart || firstForm?.saving"
                @click="addFirst(true)"
              >Add &amp; start</UiButton>
            </template>
          </div>
        </template>
      </section>
    </div>
  </div>
</template>

<style scoped src="./Onboarding.css"></style>
