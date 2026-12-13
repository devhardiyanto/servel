<script setup lang="ts">
// Tab Welcome (KD-C1): Recent untuk
// membuka lagi yang terakhir dipakai.
import { computed } from 'vue'
import Icon from './Icon.vue'
import { address, colorCss, kindLabel, recentConnections } from '../connections'
import { db, selectConnection } from '../store'

const emit = defineEmits<{ newConnection: []; importConnections: [] }>()

const fromProjects = computed(() => db.connections.filter((c) => c.source === 'linked').length)
const recent = computed(() => {
  const r = recentConnections(db.connections)
  return r.length ? r : db.connections.filter((c) => c.source === 'linked').slice(0, 3)
})
const text = computed(() => {
  if (db.loading) return 'Loading your connections…'
  const n = fromProjects.value
  if (n) return `You linked ${n} connection${n === 1 ? '' : 's'} to your projects. Open one, or add another database.`
  if (db.connections.length) return 'Open a connection from the sidebar, or add another database.'
  return 'Add a database to browse its tables and edit rows. You can also link a connection to a project’s env keys.'
})
</script>

<template>
  <div class="kd-empty wl">
    <span class="wl-ic"><Icon name="db" :size="44" /></span>
    <h3>Connect to a database</h3>
    <p>{{ text }}</p>
    <div class="kd-row">
      <button type="button" class="kd-btn pri" @click="emit('newConnection')"><Icon name="plus" />New connection</button>
      <button type="button" class="kd-btn" @click="db.dialog = { kind: 'env' }">Add connection from env…</button>
      <button type="button" class="kd-btn" @click="emit('importConnections')"><Icon name="import" />Import from DBeaver or Navicat</button>
    </div>
    <div v-if="recent.length" class="kd-card wl-recent">
      <div class="kd-hl-row"><b>{{ recentConnections(db.connections).length ? 'Recent' : 'From your projects' }}</b></div>
      <button v-for="c in recent" :key="c.id" type="button" class="kd-hl-row wl-row" @click="selectConnection(c.id)">
        <span class="kd-sw" :style="{ background: colorCss(c.color, c.id) }" aria-hidden="true"></span>
        <span class="nm">{{ c.name }}</span>
        <span v-if="c.production" class="kd-tag err">production</span>
        <span class="kd-sp"></span>
        <span class="kd-faint">{{ c.serverVersion ?? kindLabel(c.kind) }} · {{ address(c) }}</span>
      </button>
    </div>
    <p class="kd-help">Ctrl N new connection · Ctrl P search · F5 refresh</p>
  </div>
</template>

<style scoped>
.wl-ic { color: var(--faint); display: inline-flex; }
.wl-recent { width: min(520px, 100%); text-align: left; margin-top: 8px; }
.wl-row { width: 100%; border: 0; border-bottom: 1px solid var(--border); background: none; color: var(--text); font: inherit; text-align: left; }
.wl-row:hover { background: var(--surface); }
.wl-row:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.wl-row .nm { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.wl-row .kd-faint { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; font-size: 12px; }
</style>
