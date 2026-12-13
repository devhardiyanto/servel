<script setup lang="ts">
// Langkah tes koneksi (KD-C4, X2): lulus, gagal, atau tidak dicoba.
import { computed } from 'vue'
import Icon from './Icon.vue'
import type { Tunnel, TestResult } from '../api'
import { stepRows } from '../errors'

const props = defineProps<{ result: TestResult; tunnel: Tunnel | null; host: string; user: string }>()

const failedStep = computed(() => props.result.steps.find(s => !s.ok))
const rows = computed(() => stepRows(props.result, {
  tunnel: props.tunnel ? `SSH to ${props.tunnel.user ? props.tunnel.user + '@' : ''}${props.tunnel.host}:${props.tunnel.port}` : 'SSH tunnel',
  connect: props.host ? `${props.tunnel ? 'Forward' : 'Connect'} to ${props.host}` : 'Connect to server',
  auth: props.result.error?.kind === 'tls' ? 'Set up TLS' : props.user ? `Log in as ${props.user}` : 'Handshake and login',
  query: 'Run a test query',
}, !!props.tunnel))
</script>

<template>
  <ul class="ts" aria-label="Test steps">
    <li v-for="r in rows" :key="r.step" :class="r.state">
      <span class="ic">
        <Icon v-if="r.state === 'ok'" name="check" />
        <Icon v-else-if="r.state === 'err'" name="x" />
        <Icon v-else name="dot" />
      </span>
      <span class="lb">{{ r.label }}<span class="sr-only">: {{ r.state === 'ok' ? 'passed' : r.state === 'err' ? 'failed' : 'not tried' }}</span></span>
      <span class="r" :title="r.note"><template v-if="r.state === 'err' && failedStep">{{ failedStep.ms }} ms · </template>{{ r.note }}</span>
    </li>
  </ul>
</template>

<style scoped>
.ts { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
.ts li { display: grid; grid-template-columns: 16px minmax(0, 1fr) auto; gap: 8px; align-items: center; font-size: 12.5px; min-height: 22px; }
.ts .ic { display: inline-flex; }
.ts .lb { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ts .r { font: 11.5px var(--font-mono); color: var(--muted); max-width: 320px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; user-select: text; }
.ts .ok .ic { color: var(--green); }
.ts .err { color: var(--red); }
.ts .err .r { color: var(--red); }
.ts .no { color: var(--faint); }
</style>
