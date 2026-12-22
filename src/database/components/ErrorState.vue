<script setup lang="ts">
// Keadaan gagal (KD-X2): judul per jenis error, langkah tes bila ada, aksi
// utama sesuai jenis (Edit connection, Retry, tunnel, Unlock), dan selalu
// Copy details.
import { computed } from 'vue'
import Icon from './Icon.vue'
import TestSteps from './TestSteps.vue'
import type { Connection, DbError, TestResult } from '../api'
import { errorDetails, errorView } from '../errors'
import { address } from '../connections'
import { copyText, editConnection, requestUnlock } from '../store'

const props = defineProps<{ error: DbError; subject: string; context: string; conn?: Connection | null; test?: TestResult | null; testing?: boolean; busy?: boolean }>()
const emit = defineEmits<{ retry: []; unlocked: [] }>()

const view = computed(() => errorView(props.error, props.subject))

async function primary(): Promise<void> {
  const c = props.conn
  switch (view.value.primary) {
    case 'retry': emit('retry'); break
    case 'editConnection': if (c) editConnection(c.id, 'general'); break
    case 'tunnelSettings': if (c) editConnection(c.id, 'tunnel'); break
    case 'unlock': if (c && (await requestUnlock(c.id))) emit('unlocked'); break
  }
}

function copy(): void {
  let text = errorDetails(props.error, props.context)
  if (props.conn) text += `\nConnection: ${props.conn.kind} ${address(props.conn)}${props.conn.tunnel ? ` via SSH ${props.conn.tunnel.host}` : ''}`
  void copyText(text, 'Error details copied.')
}
</script>

<template>
  <section class="es" role="alert">
    <h3>{{ view.title }}</h3>
    <p class="msg kd-mono">{{ error.message }}</p>
    <TestSteps v-if="test && conn && !test.ok" :result="test" :tunnel="conn.tunnel" :host="address(conn)" :user="conn.user" />
    <p v-else-if="testing" class="kd-help kd-row"><span class="kd-spin" aria-hidden="true"></span>Checking which step fails…</p>
    <p class="kd-help">{{ view.hint }}</p>
    <div class="kd-row acts">
      <button v-if="view.primary === 'editConnection' || view.primary === 'tunnelSettings'" type="button" class="kd-btn sm" :disabled="busy" @click="emit('retry')">Retry</button>
      <button v-if="conn && (error.kind === 'network' || error.kind === 'timeout')" type="button" class="kd-btn sm" @click="editConnection(conn.id, conn.tunnel ? 'tunnel' : 'general')">Edit connection</button>
      <button type="button" class="kd-btn sm quiet" @click="copy"><Icon name="copy" />Copy details</button>
      <span class="kd-sp"></span>
      <button v-if="view.primary !== 'none' && (view.primary === 'retry' || conn)" type="button" class="kd-btn sm" :class="{ pri: view.primary !== 'unlock', 'danger solid': view.primary === 'unlock' }" :disabled="busy" @click="primary">
        <span v-if="busy" class="kd-spin" aria-hidden="true"></span>{{ view.primaryLabel }}
      </button>
    </div>
  </section>
</template>

<style scoped>
.es { display: flex; flex-direction: column; gap: 10px; max-width: 560px; width: 100%; padding: 16px 18px; border: 1px solid var(--border); border-radius: var(--radius-md); background: var(--surface); text-align: left; }
.es h3 { margin: 0; font-size: 15px; font-weight: 600; }
.es .msg { margin: 0; color: var(--red); font-size: 12.5px; word-break: break-word; user-select: text; }
.es p { margin: 0; }
.acts { flex-wrap: wrap; margin-top: 2px; }
</style>
