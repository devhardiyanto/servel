<script setup lang="ts">
// Koneksi dan database tujuan tab query (KD-Q1).
import type { Connection } from '../api'
import { colorCss } from '../connections'
import type { Tab } from '../store'
import LockChip from './LockChip.vue'

defineProps<{ tab: Tab; connection?: Connection | null; targets: Connection[]; databases: string[]; database: string; busy: boolean }>()
</script>

<template>
  <div class="dq-target">
    <span class="bd-pick"><span v-if="connection" class="kd-sw" :style="{ background: colorCss(connection.color, connection.id) }" aria-hidden="true"></span><select v-model="tab.connId" aria-label="Connection" :title="connection?.name" :disabled="busy || tab.embedded">
      <option :value="null">Choose a connection</option>
      <option v-for="c in targets" :key="c.id" :value="c.id">{{ c.name }}</option>
    </select></span>
    <span class="bd-pick"><select v-model="tab.queryDatabase" aria-label="Database" :title="database" :disabled="busy || !databases.length || tab.embedded">
      <option v-if="!databases.length" value="">Default database</option>
      <option v-for="name in databases" :key="name">{{ name }}</option>
    </select></span>
    <LockChip v-if="connection?.production" :conn-id="connection.id" compact />
  </div>
</template>
