<script setup lang="ts">
// New connection (pilih tipe, lalu form) atau Edit connection (langsung form).
import { computed, ref } from 'vue'
import TypePicker from './TypePicker.vue'
import ConnectionForm from './ConnectionForm.vue'
import type { Connection, DbKind } from '../api'
import { blankInput, inputFrom } from '../connections'
import { connById, db, disconnect, live, refreshLock, selectConnection, toast, upsertConnection, type FormSection } from '../store'

const props = defineProps<{ editId: string | null; section: FormSection }>()
const emit = defineEmits<{ close: [] }>()

const kind = ref<DbKind | null>(null)
const existing = computed(() => connById(props.editId))
const initial = computed(() => (existing.value ? inputFrom(existing.value) : kind.value ? blankInput(kind.value) : null))

async function saved(c: Connection, andConnect: boolean): Promise<void> {
  const wasLive = live(c.id).status === 'connected'
  upsertConnection(c)
  emit('close')
  if (c.production) void refreshLock(c.id)
  else delete db.locks[c.id]
  // Setelan berubah: sambungan lama memakai setelan lama.
  if (wasLive) await disconnect(c.id)
  if (andConnect || wasLive) await selectConnection(c.id)
  else toast(`Saved ${c.name}.`)
}
</script>

<template>
  <ConnectionForm
    v-if="initial" :key="existing?.id ?? kind ?? ''" :initial="initial" :existing="existing" :section="section" :is-new="!existing"
    @back="kind = null" @close="emit('close')" @saved="saved"
  />
  <TypePicker v-else @pick="(k) => (kind = k)" @close="emit('close')" />
</template>
