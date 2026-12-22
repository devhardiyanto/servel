<script setup lang="ts">
// Koneksi dan database tujuan tab query (KD-Q1).
import type { Connection } from '../api'
import type { Tab } from '../store'
import LockChip from './LockChip.vue'

defineProps<{ tab: Tab; connection?: Connection | null; targets: Connection[]; databases: string[]; database: string; busy: boolean }>()
</script>

<template>
  <div class="dq-target">
    <select v-model="tab.connId" class="kd-input" aria-label="Connection" :title="connection?.name" :disabled="busy || tab.embedded">
      <option :value="null">Choose a connection</option>
      <option v-for="c in targets" :key="c.id" :value="c.id">{{ c.name }}</option>
    </select>
    <select v-model="tab.queryDatabase" class="kd-input" aria-label="Database" :title="database" :disabled="busy || !databases.length || tab.embedded">
      <option v-if="!databases.length" value="">Default database</option>
      <option v-for="name in databases" :key="name">{{ name }}</option>
    </select>
    <LockChip v-if="connection?.production" :conn-id="connection.id" compact />
  </div>
</template>
