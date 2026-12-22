<script setup lang="ts">
// Bagian SSL di form koneksi (KD-C3): mode enkripsi, dan untuk SQL Server
// pilihan menerima sertifikat yang tidak bisa diperiksa.
import { computed } from 'vue'
import type { Advanced, ConnectionInput, DbKind } from '../api'
import { withAdvanced } from '../connections'

const tls = defineModel<ConnectionInput['tls']>('tls', { required: true })
const advanced = defineModel<Advanced | null | undefined>('advanced', { required: true })
const props = defineProps<{ kind: DbKind; auto: boolean }>()

const modes = computed(() => (props.auto ? ['prefer', 'require'] as const : ['off', 'prefer', 'require'] as const))
const mssql = computed(() => props.kind === 'mssql')
const trust = computed(() => !!advanced.value?.trustCertificate)

const help = computed(() => {
  if (props.auto) return 'Auto follows the environment, including Azure Cache on port 6380 and secure URLs. Require always uses TLS.'
  if (tls.value === 'off') return mssql.value ? 'Only the sign-in is encrypted; queries and results travel unencrypted unless the server requires encryption.' : 'Data travels unencrypted. Fine for a database on this computer.'
  if (tls.value === 'prefer') return mssql.value ? 'Encrypt without checking the certificate. Servers that only know TLS 1.0 or 1.1 connect without SSL.' : 'Encrypt when the server supports it, otherwise connect without SSL.'
  return mssql.value ? 'Refuse to connect unless the server accepts TLS 1.2 or later and its certificate is trusted.' : 'Refuse to connect unless the server accepts SSL.'
})
</script>

<template>
  <div class="kd-f c6">
    <span class="lb" id="cf-tls">SSL</span>
    <div class="kd-seg" role="radiogroup" aria-labelledby="cf-tls" aria-describedby="cf-tls-h">
      <button v-for="o in modes" :key="o" type="button" role="radio" :aria-checked="tls === o" @click="tls = o">
        {{ o === 'off' ? 'Off' : o === 'prefer' ? (auto ? 'Auto' : 'Prefer') : 'Require' }}
      </button>
    </div>
    <span id="cf-tls-h" class="kd-help">{{ help }}</span>
  </div>
  <div v-if="mssql && tls === 'require'" class="kd-check c6">
    <button
      id="cf-trust" type="button" role="switch" class="kd-tog" :aria-checked="trust" aria-describedby="cf-trust-h"
      @click="advanced = withAdvanced(advanced, { trustCertificate: !trust })"
    ></button>
    <span class="cf-sw">
      <label for="cf-trust"><b>Trust server certificate</b></label>
      <span id="cf-trust-h" class="kd-help">Skip the certificate check. Use it for the self-signed certificate SQL Server creates by default, on a network you trust.</span>
    </span>
  </div>
</template>

<style scoped src="./connectionForm.css"></style>
