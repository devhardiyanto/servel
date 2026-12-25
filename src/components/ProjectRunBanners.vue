<script setup lang="ts">
// Kartu keadaan di atas Overview: batas restart, port bentrok, gagal start,
// build gagal, berhenti, dan tidak menjawab. Hanya satu yang tampil per keadaan.
import { computed } from 'vue'
import PortOwnerBanner from '@/components/PortOwnerBanner.vue'
import OpenOutcomeCard from '@/components/OpenOutcomeCard.vue'
import RestartLimitCard from '@/components/RestartLimitCard.vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiIcon from '@/components/ui/UiIcon.vue'
import { useOpenOutcome } from '@/composables/useOpenOutcome'
import { useProjectActions } from '@/composables/useProjectActions'
import { useProjectRuntime } from '@/composables/useProjectRuntime'
import type { useProjectOverview } from '@/composables/useProjectOverview'
import type { Project } from '@/types/mise'

const props = defineProps<{ p: Project; overview: ReturnType<typeof useProjectOverview> }>()
const emit = defineEmits<{ editIn: []; env: [] }>()

const runtime = useProjectRuntime()
const actions = useProjectActions()
const state = computed(() => runtime.stateOf(props.p.id))
const info = computed(() => runtime.infoOf(props.p.id))
const busy = computed(() => !!actions.busy.value[props.p.id])
const error = computed(() => actions.errors.value[props.p.id] ?? '')
const startAgain = async () => ((await actions.start(props.p)) ? null : actions.errors.value[props.p.id] || 'the project did not start')
const outcome = computed(() => useOpenOutcome().outcomes.value[props.p.id] ?? null)
const {
  busyPort, portSuggestion, printedPort, usePort, openPrinted, buildFailed, buildStep, openingNow, profileServices,
} = props.overview
</script>

<template>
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
      <UiButton @click="emit('editIn')">Open in VS Code</UiButton>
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
      <UiButton @click="emit('env')">Environment</UiButton>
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
</template>

<style scoped>
.pd-mono { font-family: var(--font-mono); font-weight: 500; }
.pd-lastline { font: 400 var(--text-xs) var(--font-mono); color: var(--red); overflow-wrap: anywhere; }
</style>
