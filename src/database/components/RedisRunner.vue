<script setup lang="ts">
// Command runner di bawah nilai key (KD-R1): satu perintah per baris, balasan seperti redis-cli.
import { nextTick, ref } from 'vue'
import { asDbError, dbRedisConsole } from '../api'
import { errorMessage } from '../databaseTools'
import { replyText } from '../redisKeys'
import { withWriteLock } from '../store'
import Icon from './Icon.vue'

const props = defineProps<{ id: string; base: string; label: string }>()
const busy = defineModel<boolean>('busy', { required: true })
const command = ref('')
const history = ref<{ command: string; result: string; failed: boolean }[]>([])
const output = ref<HTMLElement>()
let recall = -1

async function run(): Promise<void> {
  const input = command.value.trim()
  if (!input || busy.value) return
  busy.value = true
  recall = -1
  try {
    const result = await withWriteLock(props.base, () => dbRedisConsole(props.id, input).then((data) => ({ data })))
    if (result === null) return
    history.value.push({ command: input, result: replyText(result.data), failed: false })
    command.value = ''
  } catch (error) {
    history.value.push({ command: input, result: errorMessage(asDbError(error)), failed: true })
  } finally {
    if (history.value.length > 50) history.value.shift()
    busy.value = false
    void nextTick(() => output.value?.scrollTo({ top: output.value.scrollHeight }))
  }
}

/** Panah atas dan bawah: perintah sebelumnya. */
function previous(by: number): void {
  const list = history.value
  if (!list.length) return
  recall = Math.max(-1, Math.min(list.length - 1, recall + by))
  command.value = recall < 0 ? '' : list[list.length - 1 - recall].command
}
</script>

<template>
  <section class="nr-runner" aria-label="Command runner">
    <header><Icon name="terminal" /><b>Command runner</b><span class="kd-help">Type one Redis command, like in redis-cli. Commands that remove many keys are not run here.</span><span class="kd-sp"></span>
      <button class="kd-btn sm quiet" type="button" :disabled="!history.length" @click="history = []">Clear</button></header>
    <div ref="output" class="out" tabindex="0" role="log" aria-label="Command output">
      <span class="kd-faint">{{ label }}</span>
      <div v-for="(entry, index) in history" :key="index"><b>&gt; {{ entry.command }}</b><pre :class="{ e: entry.failed }">{{ entry.result }}</pre></div>
    </div>
    <form @submit.prevent="run">
      <span aria-hidden="true">&gt;</span>
      <input v-model="command" class="kd-input mono" aria-label="Redis command" placeholder="HGET user:18:profile plan" autocomplete="off" spellcheck="false"
        @keydown.up.prevent="previous(1)" @keydown.down.prevent="previous(-1)" />
      <button type="submit" class="kd-btn sm" :disabled="busy || !command.trim()"><Icon name="play" />{{ busy ? 'Running…' : 'Run' }}</button>
    </form>
  </section>
</template>
