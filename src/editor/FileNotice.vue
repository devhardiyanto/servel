<script setup lang="ts">
// Kartu pesan satu file: konflik, dihapus, gagal simpan, file besar (WS-F7 sampai F10, E7).
import { computed } from 'vue'
import UiBanner from '@/components/ui/UiBanner.vue'
import type { Banner, Tab } from './editorTypes'

export type NoticeAct = 'compare' | 'overwrite' | 'disk' | 'keep' | 'save' | 'saveAs' | 'close' | 'logs' | 'dismiss'
const props = defineProps<{ tab: Tab; banner: Banner }>()
const emit = defineEmits<{ act: [name: NoticeAct] }>()

const TONE: Record<Banner['kind'], 'info' | 'warn' | 'err'> = {
  conflict: 'warn', changed: 'warn', deleted: 'err', error: 'err', large: 'info', line: 'info',
}
const isLog = computed(() => /[\\/]storage[\\/]logs[\\/][^\\/]+\.log$/i.test(props.tab.path))
</script>

<template>
  <UiBanner class="ke-note" :tone="TONE[banner.kind]" :title="banner.title" :dismissible="banner.kind === 'line' || banner.kind === 'large'" @dismiss="emit('act', 'dismiss')">
    {{ banner.text }}
    <template v-if="banner.kind !== 'line' && (banner.kind !== 'large' || isLog)" #actions>
      <template v-if="banner.kind === 'conflict' || banner.kind === 'changed'">
        <button v-if="!tab.compare && !tab.large" type="button" class="ke-btn pri" @click="emit('act', 'compare')">Compare</button>
        <button type="button" class="ke-btn" :class="{ pri: tab.compare }" @click="emit('act', 'overwrite')">Overwrite with mine</button>
        <button type="button" class="ke-btn" @click="emit('act', 'disk')">Use disk version</button>
        <button v-if="tab.compare" type="button" class="ke-btn quiet" @click="emit('act', 'keep')">Keep editing</button>
      </template>
      <template v-else-if="banner.kind === 'deleted'">
        <button type="button" class="ke-btn" @click="emit('act', 'overwrite')">Save to restore</button>
        <button type="button" class="ke-btn quiet" @click="emit('act', 'close')">Close</button>
      </template>
      <template v-else-if="banner.kind === 'error'">
        <button type="button" class="ke-btn" @click="emit('act', 'saveAs')">Save as…</button>
        <button type="button" class="ke-btn" @click="emit('act', 'save')">Try again</button>
      </template>
      <button v-else type="button" class="ke-btn quiet" @click="emit('act', 'logs')">Open in Logs</button>
    </template>
  </UiBanner>
</template>
