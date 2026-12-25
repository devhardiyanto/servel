<script setup lang="ts">
// Dialog "Save changes to …?" untuk useUnsavedGuard. Dipasang sekali di App.
import UiModal from '@/components/ui/UiModal.vue'
import UiButton from '@/components/ui/UiButton.vue'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'

const { source, asking, saving, choose } = useUnsavedGuard()
</script>

<template>
  <UiModal :open="!!asking && !!source" :title="`Save changes to ${source?.label}?`" size="sm" @close="choose('stay')">
    <p>
      <template v-if="source?.changes">You changed {{ source.changes }} {{ source.changes === 1 ? 'variable' : 'variables' }} in {{ source.owner }}.</template>
      <template v-else>The Environment of {{ source?.owner }} has changes that are not saved yet.</template>
      If you leave now without saving, they are lost.
    </p>
    <template #footer>
      <UiButton variant="quiet" size="md" class="ucm-discard" :disabled="saving" @click="choose('discard')">Discard changes</UiButton>
      <UiButton size="md" data-autofocus :disabled="saving" @click="choose('stay')">Stay here</UiButton>
      <UiButton variant="accent" size="md" :loading="saving" @click="choose('save')">Save</UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.ucm-discard { margin-right: auto; }
</style>
