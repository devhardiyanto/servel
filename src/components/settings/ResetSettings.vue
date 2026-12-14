<script setup lang="ts">
import { computed } from 'vue'
import { ask } from '@tauri-apps/plugin-dialog'
import { useConfig } from '@/composables/useConfig'
import { useLogs } from '@/composables/useLogs'
import SettingRow from '@/components/SettingRow.vue'
import UiButton from '@/components/ui/UiButton.vue'

const { config, reset } = useConfig()

const resetMessage = computed(() => {
  const n = config.value.projects?.length ?? 0
  const what = n ? `all ${n} project${n === 1 ? '' : 's'}, their environments and groups` : 'your projects'
  return `This removes ${what}, your service profiles and custom services from Kova, then opens setup again. Project folders and database volumes stay on disk.`
})

async function handleReset(): Promise<void> {
  let ok = false
  try {
    ok = await ask(resetMessage.value, { title: 'Reset Kova?', kind: 'warning', okLabel: 'Remove everything and reset' })
  } catch {
    ok = window.confirm(resetMessage.value)
  }
  if (!ok) return
  await reset()
  const { push } = useLogs('KOVA')
  push({ ts: new Date().toTimeString().slice(0, 8), src: 'KOVA', text: 'settings reset to defaults' })
}
</script>

<template>
  <div class="section-block section-block--danger">
    <h2 class="section-title section-title--red">Danger zone</h2>

    <SettingRow
      label="Reset Kova"
      desc="Removes all projects, environments, profiles and custom services from Kova. Folders and databases stay on disk."
    >
      <UiButton variant="danger" @click="handleReset">Reset</UiButton>
    </SettingRow>
  </div>
</template>

<style scoped src="./sections.css"></style>
