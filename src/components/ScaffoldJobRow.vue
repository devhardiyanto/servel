<script setup lang="ts">
// UX-10: New project yang disembunyikan. Progres singkat dan View details,
// yang membuka dialog yang sama dengan langkah dan output yang sama.
import { computed } from 'vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiButton from '@/components/ui/UiButton.vue'
import { jobStatus, useScaffoldJob } from '@/composables/useScaffoldJob'
import { useProjectActions } from '@/composables/useProjectActions'

const job = useScaffoldJob()
const actions = useProjectActions()
const visible = computed(() => job.hidden.value && job.phase.value !== 'idle' && !actions.creating.value)
const tone = computed(() => (job.phase.value === 'running' ? 'pending' : job.phase.value === 'done' ? 'ok' : job.phase.value === 'cancelled' ? 'warn' : 'err'))

function details(): void {
  job.hidden.value = false
  actions.creating.value = true
}
</script>

<template>
  <UiBanner v-if="visible" :tone="tone" :title="`New project · ${job.name.value}`" class="sjr">
    {{ job.cancelError.value || jobStatus(job.phase.value, job.step.value) }}
    <template #actions>
      <UiButton v-if="job.phase.value === 'running'" :disabled="job.cancelling.value || job.cancelled.value" @click="job.cancel()">{{ job.cancelError.value ? 'Try cancel again' : 'Cancel' }}</UiButton>
      <UiButton variant="accent" @click="details">View details</UiButton>
    </template>
  </UiBanner>
</template>

<style scoped>
.sjr { margin: 0 0 8px; }
</style>
