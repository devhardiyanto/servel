<script setup lang="ts">
// UX-08 / UX-11: Open yang gagal. Tahap service, dev server dan browser,
// penyebabnya, lalu View log dan satu aksi pemulihan (Use <port> atau Retry).
// Ganti port memakai dialog Services › Change port yang sudah ada, jadi
// pengguna mengonfirmasi dan peringatan env tetap tampil. Env tidak diubah.
import { computed, ref } from 'vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiButton from '@/components/ui/UiButton.vue'
import ServicePortModal from '@/components/ServicePortModal.vue'
import { useProjectActions } from '@/composables/useProjectActions'
import { useOpenOutcome } from '@/composables/useOpenOutcome'
import { useServices } from '@/composables/useServices'
import { outcomeFix, outcomeSteps, type OpenOutcome } from '@/utils/openOutcome'
import type { PortChange } from '@/utils/portChange'
import type { Project } from '@/types/mise'

const props = defineProps<{ project: Project; outcome: OpenOutcome; services: string[] }>()

const actions = useProjectActions()
const open = useOpenOutcome()
const { definitions } = useServices()

const container = computed(() => props.project.runMode === 'dockerfile' || props.project.runMode === 'compose')
const steps = computed(() => outcomeSteps(props.outcome, props.services, container.value))
const fix = computed(() => outcomeFix(props.outcome))
const portDef = ref<ReturnType<typeof findDef>>(null)
/** Project ini masih menyebut port lama di Environment (UX-04). */
const envNote = ref('')
const opening = computed(() => !!actions.opening.value[props.project.id])

function findDef(id: string) {
  return definitions.value.find((d) => d.id === id) ?? null
}

function onFix(): void {
  const f = fix.value
  if (f.kind === 'service-port') portDef.value = findDef(f.serviceId)
  else void actions.open(props.project)
}

function onChanged(change: PortChange): void {
  open.serviceMoved(props.project.id, change.to)
  envNote.value = change.projects.includes(props.project.name)
    ? `The Environment of ${props.project.name} still uses ${change.from}. Update it before you retry if the app reads that value.`
    : ''
}
</script>

<template>
  <UiBanner tone="err" :title="`${project.name} wasn't opened`">
    {{ outcome.cause }}
    <ol class="oc-steps" aria-label="Open steps">
      <li v-for="(s, i) in steps" :key="s.label" :class="`oc-step oc-step--${s.status}`">
        <span class="oc-n" aria-hidden="true">{{ i + 1 }}</span>
        <span class="oc-label">{{ s.label }}</span>
        <span class="oc-status">{{ s.text }}</span>
      </li>
    </ol>
    <span v-if="envNote" class="oc-env" role="status">{{ envNote }}</span>
    <template #actions>
      <UiButton @click="actions.viewLog(project)">View log</UiButton>
      <UiButton
        v-if="fix.kind === 'service-port'"
        variant="accent"
        :disabled="!findDef(fix.serviceId)"
        @click="onFix"
      >Use {{ fix.port }}</UiButton>
      <UiButton v-else variant="accent" :loading="opening" :disabled="opening" @click="onFix">Retry</UiButton>
    </template>
  </UiBanner>
  <ServicePortModal
    v-if="portDef"
    :open="!!portDef"
    :def="portDef"
    :suggestion="fix.kind === 'service-port' ? fix.port : null"
    @close="portDef = null"
    @changed="onChanged"
  />
</template>

<style scoped>
.oc-steps { list-style: none; margin: 8px 0 0; padding: 0; display: grid; gap: 4px; }
.oc-step { display: grid; grid-template-columns: 20px 1fr auto; gap: 8px; align-items: center; color: var(--text); }
.oc-n { width: 20px; height: 20px; border-radius: 50%; display: grid; place-items: center; font-size: var(--text-xs); border: 1px solid var(--border-strong); color: var(--muted); }
.oc-status { font-size: var(--text-xs); color: var(--muted); }
.oc-step--failed .oc-n { border-color: var(--red); color: var(--red); }
.oc-step--failed .oc-status { color: var(--red); }
.oc-step--done .oc-status { color: var(--green); }
.oc-step--skipped, .oc-step--not-opened { color: var(--muted); }
.oc-env { display: block; margin-top: 8px; }
</style>
