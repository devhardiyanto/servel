<script setup lang="ts">
// Setting dari `.code-workspace` satu folder yang dipakai project ini (canvas W9).
import { ref } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import AppliedSettingsModal from '@/components/AppliedSettingsModal.vue'
import { useConfig } from '@/composables/useConfig'
import { baseName } from '@/utils/paths'

defineProps<{ projectId: string; file: string }>()
const { updateProject } = useConfig()
const show = ref(false)
</script>

<template>
  <span :title="file">Settings from {{ baseName(file) }}</span>
  <span class="wf-acts">
    <UiButton variant="quiet" @click="show = true">What was applied</UiButton>
    <UiButton variant="quiet" title="The file stays unchanged" @click="updateProject(projectId, { workspaceFile: null })">Stop using</UiButton>
  </span>
  <AppliedSettingsModal v-model="show" :source="file" />
</template>

<style scoped>
.wf-acts { display: inline-flex; flex-wrap: wrap; }
</style>
