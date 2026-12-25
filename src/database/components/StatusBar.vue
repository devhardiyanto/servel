<script setup lang="ts">
// Status bar Kova Database: koneksi aktif, server, database, tabel aktif
// dengan jumlah barisnya (KD-D1, OT-09), dan posisi kursor tab query (KD-Q1).
import { computed } from 'vue'
import LockChip from './LockChip.vue'
import { colorCss, isBrowsable, kindLabel } from '../connections'
import { activeTab, currentConn, db, live } from '../store'

defineProps<{ dbName: string }>()
const cur = computed(() => currentConn())
const curLive = computed(() => (cur.value ? live(cur.value.id) : null))
const tableInfo = computed(() => {
  const t = activeTab()
  if (t.kind === 'mongo') {
    const count = db.rowCounts[t.id]
    return count == null ? t.title : `${t.title} · ${count.toLocaleString('en-US')} document${count === 1 ? '' : 's'}`
  }
  if (t.kind !== 'table' || !t.table) return ''
  const n = db.rowCounts[t.id]
  return n == null ? t.table.name : `${t.table.name} · ${n.toLocaleString('en-US')} row${n === 1 ? '' : 's'}`
})
const queryInfo = computed(() => {
  const t = activeTab()
  const c = t.kind === 'query' ? db.queryCursor[t.id] : undefined
  if (!c) return null
  return { cursor: `Ln ${c.line}, Col ${c.col}`, ran: c.ran ? `${c.ran} statement${c.ran === 1 ? '' : 's'} ran` : '' }
})
</script>

<template>
  <footer class="da-st">
    <template v-if="cur">
      <span class="it"><span class="kd-sw" :style="{ background: colorCss(cur.color, cur.id) }" aria-hidden="true"></span>{{ cur.name }}</span>
      <span class="it">{{ curLive?.serverVersion ?? cur.serverVersion ?? kindLabel(cur.kind) }}</span>
      <span v-if="dbName" class="it">{{ dbName }}</span>
      <span v-if="tableInfo" class="it">{{ tableInfo }}</span>
      <template v-if="queryInfo"><span class="it">{{ queryInfo.cursor }}</span><span v-if="queryInfo.ran" class="it">{{ queryInfo.ran }}</span></template>
      <span v-if="curLive?.status === 'error'" class="it bad">Connection failed</span>
      <span v-else-if="curLive?.status === 'connecting'" class="it">Connecting…</span>
      <span v-else-if="curLive?.status !== 'connected' && isBrowsable(cur.kind)" class="it">Not connected</span>
      <span v-if="cur.production" class="kd-tag err">production</span>
      <LockChip v-if="cur.production" :conn-id="cur.id" />
    </template>
    <span v-else class="it">No connection selected</span>
    <span class="kd-sp"></span>
    <span class="it">{{ db.connections.length }} connection{{ db.connections.length === 1 ? '' : 's' }}</span>
    <span class="it">Kova Database</span>
  </footer>
</template>

<style scoped>
.da-st { grid-column: 1 / 4; display: flex; align-items: center; gap: 12px; padding: 0 10px; border-top: 1px solid var(--border); background: var(--surface); font-size: 12px; color: var(--muted); white-space: nowrap; overflow: hidden; }
.da-st .it { display: inline-flex; align-items: center; gap: 6px; }
.da-st .it.bad { color: var(--red); }
</style>
