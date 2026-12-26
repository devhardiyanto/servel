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
import { useRestartLimits } from '@/composables/useRestartLimits'
import { keyOf } from '@/utils/restartLimit'
import LogTail from '@/components/LogTail.vue'
import type { Project } from '@/types/mise'

const props = defineProps<{ p: Project; overview: ReturnType<typeof useProjectOverview> }>()
const emit = defineEmits<{ editIn: []; env: [] }>()

const runtime = useProjectRuntime()
const actions = useProjectActions()
const state = computed(() => runtime.stateOf(props.p.id))
const info = computed(() => runtime.infoOf(props.p.id))
const busy = computed(() => !!actions.busy.value[props.p.id])
const error = computed(() => actions.errors.value[props.p.id] ?? '')
/** Restart otomatis sudah menyerah: kartunya sendiri sudah punya View log dan Start again. */
const limited = computed(() => !!useRestartLimits().limits.value[keyOf('project', props.p.id)])
/** Proses selesai tanpa pernah menjawab di port; Rust menulis sarannya di baris terakhir. */
const notListening = computed(() => /without listening on port/.test(info.value?.lastLine ?? ''))
const listenAdvice = computed(() => (info.value?.lastLine ?? '').replace('<command>', props.p.command?.trim() || '<command>'))
const note = computed(() => actions.portNotes.value[props.p.id] ?? null)
function dismissNote(): void {
  const { [props.p.id]: _gone, ...rest } = actions.portNotes.value
  actions.portNotes.value = rest
}
const startAgain = async () => ((await actions.start(props.p)) ? null : actions.errors.value[props.p.id] || 'the project did not start')
const outcome = computed(() => useOpenOutcome().outcomes.value[props.p.id] ?? null)
const {
  busyPort, portSuggestion, printedPort, usePort, openPrinted, buildFailed, building, buildLines, buildProgress,
  buildStep, openingNow, profileServices,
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
    @use-port="(port) => usePort(port)"
    choosable
    @choose="actions.editingId.value = p.id"
    @stopped="actions.start(p)"
  />
  <UiBanner v-else-if="error && !outcome" tone="err" :title="`Something went wrong with ${p.name}`">
    {{ error }}
    <template v-if="actions.startFailed.value[p.id]" #actions>
      <UiButton @click="actions.viewLog(p)">View log</UiButton>
      <UiButton variant="accent" :loading="busy" @click="actions.start(p)">Retry</UiButton>
    </template>
  </UiBanner>
  <UiBanner v-else-if="buildFailed" tone="err" title="The image did not build">
    <span v-if="buildStep">{{ buildStep[0].toUpperCase() + buildStep.slice(1) }}: </span><code v-if="info?.lastLine" class="pd-lastline">{{ info.lastLine }}</code>
    <template #actions>
      <UiButton @click="actions.viewLog(p)">View log</UiButton>
      <UiButton @click="emit('editIn')">Open in VS Code</UiButton>
      <UiButton variant="accent" :loading="busy" @click="actions.start(p)">Retry</UiButton>
    </template>
  </UiBanner>
  <UiBanner
    v-else-if="state === 'exited' && !outcome && !limited && notListening"
    tone="err"
    :title="`Ended without listening on :${p.port}`"
  >
    {{ listenAdvice }}
    <template #actions>
      <UiButton variant="accent" @click="actions.editingId.value = p.id">Edit command</UiButton>
      <UiButton @click="actions.viewLog(p)">View log</UiButton>
      <UiButton variant="quiet" :loading="busy" @click="actions.start(p)">Start again</UiButton>
    </template>
  </UiBanner>
  <UiBanner
    v-else-if="state === 'exited' && !outcome && !limited"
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
      <UiButton variant="accent" :loading="busy" @click="usePort(printedPort, 'printed')">Use {{ printedPort }} for {{ p.name }}</UiButton>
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
  <UiBanner v-if="note && !busyPort && !error" tone="info" :title="`Port ${note.kind === 'moved' ? 'changed' : 'set'} to ${note.to}`" dismissible @dismiss="dismissNote">
    <template v-if="note.kind === 'moved'">Saved in Project settings. The other program keeps {{ note.from }}.</template>
    <template v-else>Saved in Project settings, because the app chose it. To keep {{ note.from }}, add <code class="pd-mono">--port {port}</code> to the command and set the port back.</template>
  </UiBanner>
  <section v-if="building || (buildFailed && buildLines.length)" class="prb-build">
    <h3 class="prb-title">Build output<span v-if="building && buildStep"> · {{ buildStep }}</span></h3>
    <progress v-if="building" class="ui-progress" v-bind="buildProgress ?? {}" :aria-label="`Building the image${buildStep ? `, ${buildStep}` : ''}`"></progress>
    <LogTail :lines="buildLines" :show-source="false" max-height="240px" />
  </section>
</template>

<style scoped>
.pd-mono { font-family: var(--font-mono); font-weight: 500; }
.pd-lastline { font: 400 var(--text-xs) var(--font-mono); color: var(--red); overflow-wrap: anywhere; }
.prb-build { display: flex; flex-direction: column; gap: var(--space-2); }
.prb-title { margin: 0; font-size: var(--text-xs); font-weight: 600; color: var(--muted); }
</style>
