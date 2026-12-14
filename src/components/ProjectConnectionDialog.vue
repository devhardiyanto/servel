<script setup lang="ts">
// Tab Database project: koneksi manual (tanpa env) untuk project ini, atau
// Edit connection pada koneksi manual. Nilainya disimpan seperti koneksi
// Kova Database biasa; password di keyring OS.
import { computed, ref } from 'vue'
import TypePicker from '@/database/components/TypePicker.vue'
import ConnectionForm from '@/database/components/ConnectionForm.vue'
import { blankInput, inputFrom } from '@/database/connections'
import type { Connection, DbKind } from '@/database/api'

const props = defineProps<{ projectId: string; projectName: string; existing?: Connection }>()
const emit = defineEmits<{ close: []; saved: [connection: Connection, connect: boolean] }>()

const kind = ref<DbKind | null>(null)
const initial = computed(() => {
  if (props.existing) return inputFrom(props.existing)
  if (!kind.value) return null
  return { ...blankInput(kind.value), name: props.projectName, projectId: props.projectId }
})
</script>

<template>
  <ConnectionForm
    v-if="initial" :initial="initial" :existing="existing ?? null" section="general" :is-new="!existing"
    @back="kind = null" @close="emit('close')" @saved="(c, connect) => emit('saved', c, connect)"
  />
  <TypePicker v-else @pick="(k) => (kind = k)" @close="emit('close')" />
</template>
