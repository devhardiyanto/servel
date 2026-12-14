<script setup lang="ts">
// UX-09: restart otomatis berhenti di batasnya. View log dan Start again
// (jalur manual yang sama dengan Start). Kartu hilang saat target pulih.
import { computed, watch } from 'vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import UiButton from '@/components/ui/UiButton.vue'
import { useRestartLimits } from '@/composables/useRestartLimits'
import { keyOf, limitText } from '@/utils/restartLimit'

const props = defineProps<{ kind: 'project' | 'service'; id: string; running: boolean; start: () => Promise<string | null> }>()
const emit = defineEmits<{ log: [] }>()

const store = useRestartLimits()
const limit = computed(() => store.limits.value[keyOf(props.kind, props.id)] ?? null)

// Pulih (dinyalakan dari mana pun): kartu tidak relevan lagi.
watch(() => props.running, (up) => up && store.clear(props.kind, props.id), { immediate: true })
</script>

<template>
  <UiBanner v-if="limit" tone="err" title="Automatic restart stopped">
    {{ limitText(limit) }}
    <template #actions>
      <UiButton @click="emit('log')">View log</UiButton>
      <UiButton variant="accent" :loading="limit.busy" :disabled="limit.busy" @click="store.startAgain(kind, id, start)">Start again</UiButton>
    </template>
  </UiBanner>
</template>
