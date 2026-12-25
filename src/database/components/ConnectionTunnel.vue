<script setup lang="ts">
// Bagian Tunnel / Proxy di form koneksi (KD-C4).
import { computed } from 'vue'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import Icon from './Icon.vue'
import type { TestResult, Tunnel } from '../api'

const tunnel = defineModel<Tunnel | null>({ required: true })
const secret = defineModel<string>('secret', { required: true })
const touched = defineModel<boolean>('touched', { required: true })
const props = defineProps<{ invalid: boolean; testing: 'all' | 'tunnel' | null; result: TestResult | null }>()
const emit = defineEmits<{ test: [] }>()

const tunnelStep = computed(() => props.result?.steps.find((s) => s.step === 'tunnel') ?? null)

function setTunnel(on: boolean): void {
  tunnel.value = on ? (tunnel.value ?? { kind: 'ssh', host: '', port: 22, user: '', auth: 'key', keyPath: null, hasSecret: false }) : null
}

async function browseKey(): Promise<void> {
  const p = await openDialog({ title: 'Choose private key', multiple: false, directory: false })
  if (typeof p === 'string' && tunnel.value) tunnel.value.keyPath = p
}
</script>

<template>
  <div class="kd-check c6">
    <button id="cf-ssh" type="button" role="switch" class="kd-tog" :aria-checked="!!tunnel" @click="setTunnel(!tunnel)"></button>
    <label for="cf-ssh"><b>Use SSH tunnel</b></label>
  </div>
  <template v-if="tunnel">
    <div class="kd-f c4">
      <label for="cf-sh">SSH host</label>
      <input id="cf-sh" v-model="tunnel.host" class="kd-input mono" type="text" spellcheck="false" :aria-invalid="invalid && !tunnel.host" />
    </div>
    <div class="kd-f c2">
      <label for="cf-sp">SSH port</label>
      <input id="cf-sp" v-model.number="tunnel.port" class="kd-input mono" type="text" inputmode="numeric" />
    </div>
    <div class="kd-f c3">
      <label for="cf-su">SSH user</label>
      <input id="cf-su" v-model="tunnel.user" class="kd-input mono" type="text" spellcheck="false" :aria-invalid="invalid && !tunnel.user" />
    </div>
    <div class="kd-f c3">
      <span class="lb" id="cf-auth">Auth</span>
      <div class="kd-seg" role="radiogroup" aria-labelledby="cf-auth">
        <button type="button" role="radio" :aria-checked="tunnel.auth === 'key'" @click="tunnel.auth = 'key'">Key file</button>
        <button type="button" role="radio" :aria-checked="tunnel.auth === 'password'" @click="tunnel.auth = 'password'">Password</button>
        <button type="button" role="radio" :aria-checked="tunnel.auth === 'agent'" @click="tunnel.auth = 'agent'">SSH agent</button>
      </div>
    </div>
    <div v-if="tunnel.auth === 'key'" class="kd-f c4">
      <label for="cf-key">Private key</label>
      <div class="kd-row">
        <input id="cf-key" v-model="tunnel.keyPath" class="kd-input mono" type="text" spellcheck="false" placeholder="/home/dev/.ssh/id_ed25519" :aria-invalid="invalid && !tunnel.keyPath" />
        <button type="button" class="kd-btn" @click="browseKey">Browse…</button>
      </div>
    </div>
    <div v-if="tunnel.auth !== 'agent'" class="kd-f" :class="tunnel.auth === 'key' ? 'c2' : 'c3'">
      <label for="cf-ss">{{ tunnel.auth === 'key' ? 'Key passphrase' : 'SSH password' }}</label>
      <input
        id="cf-ss" v-model="secret" class="kd-input" type="password" autocomplete="new-password"
        :placeholder="tunnel.hasSecret && !touched ? 'Saved in the system keyring' : tunnel.auth === 'key' ? 'If the key has one' : ''" @input="touched = true"
      />
    </div>
    <div class="c6 kd-row cf-tt">
      <button type="button" class="kd-btn sm" :disabled="!!testing || !tunnel.host" @click="emit('test')">
        <span v-if="testing === 'tunnel'" class="kd-spin" aria-hidden="true"></span>Test SSH tunnel
      </button>
      <span v-if="result" class="kd-res" :class="tunnelStep?.ok ? 'ok' : 'err'" role="status">
        <Icon v-if="tunnelStep?.ok" name="check" />{{ tunnelStep?.ok ? `${tunnel.host} reachable, ${tunnel.auth === 'password' ? 'password' : tunnel.auth === 'agent' ? 'agent key' : 'key'} accepted · ${tunnelStep.ms} ms` : (result.error?.message ?? 'The tunnel did not open.') }}
      </span>
    </div>
    <p class="kd-help c6">Tests use a free local port, so they never collide with an open connection. Test connection below checks the whole route to the database.</p>
  </template>
  <p v-else class="kd-help c6">Turn this on when the database is only reachable through a bastion host, for example a server in a private network.</p></template>

<style scoped src="./connectionForm.css"></style>
