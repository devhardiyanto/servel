<script setup lang="ts">
// What was applied (canvas W10): setting dari satu file `.code-workspace`.
import { ref, watch } from 'vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiModal from '@/components/ui/UiModal.vue'
import AppliedSettingsList from '@/components/AppliedSettingsList.vue'
import { appliedText, codeWorkspaceSettings, type AppliedSettings } from '@/editor/api'
import { useToast } from '@/composables/useToast'
import { baseName } from '@/utils/paths'

const props = defineProps<{ source: string }>()
const open = defineModel<boolean>({ required: true })
const toast = useToast()
const applied = ref<AppliedSettings | null>(null)
const error = ref('')
watch(open, async (on) => {
  if (!on) return
  applied.value = null
  error.value = ''
  try { applied.value = await codeWorkspaceSettings(props.source) } catch (e) { error.value = String(e) }
}, { immediate: true })

async function copy(): Promise<void> {
  if (!applied.value) return
  try { await navigator.clipboard.writeText(appliedText(applied.value)); toast.show('List copied') } catch { toast.error('Could not copy to the clipboard') }
}
</script>

<template>
  <UiModal :open="open" :title="`Settings from ${baseName(source)}`" size="xl" :subtitle="source" @close="open = false">
    <p v-if="error" class="am-p">The settings could not be read: {{ error }}</p>
    <p v-else-if="applied && !applied.used.length && !applied.notUsed.length" class="am-p">This file has no settings, or it was moved or deleted. Settings › Editor in Kova applies.</p>
    <AppliedSettingsList v-else-if="applied" :applied="applied" />
    <template #footer>
      <UiButton size="md" class="am-copy" :disabled="!applied" @click="copy">Copy list</UiButton>
      <UiButton size="md" variant="accent" data-autofocus @click="open = false">Done</UiButton>
    </template>
  </UiModal>
</template>

<style scoped>
.am-p { margin: 0; }
.am-copy { margin-right: auto; }
</style>
