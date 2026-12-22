<script setup lang="ts">
// Peringatan sebelum menulis ke target production atau remote.
import { computed } from 'vue'
import type { DatabaseTarget } from '../api'
import { address, isRemote } from '../connections'
import { connById } from '../store'
import Icon from './Icon.vue'

const props = defineProps<{ target: DatabaseTarget | null; note?: string }>()
const conn = computed(() => connById(props.target?.connectionId))
const title = computed(() => {
  const c = conn.value
  if (!c) return ''
  if (c.production) return `Target is production: ${c.name}`
  return isRemote(c) ? `Target is remote: ${c.host ? address(c) : c.name}` : ''
})
const text = computed(() => [conn.value?.production ? 'Writes stay locked until you unlock them.' : '', props.note ?? ''].filter(Boolean).join(' '))
</script>

<template>
  <div v-if="title || text" class="kd-banner" :class="conn?.production ? 'err' : 'warn'" role="status">
    <Icon :name="conn?.production ? 'lock' : 'warn'" :size="16" />
    <div class="bx"><span v-if="title" class="bt">{{ title }}</span><span v-if="text" class="bm">{{ text }}</span></div>
  </div>
</template>

<style scoped>
.kd-banner { align-items: flex-start; flex: none; }
.warn > .kd-icon { color: var(--amber); }
.err > .kd-icon { color: var(--red); }
</style>
