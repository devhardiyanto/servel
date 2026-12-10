<script setup lang="ts">
// Ringkasan koneksi (KD-C6): server, asal, database. Gagal sambung tampil
// sebagai ErrorState dengan langkah yang gagal (KD-X2).
import { computed } from 'vue'
import ErrorState from './ErrorState.vue'
import Icon from './Icon.vue'
import { address, colorCss, kindLabel } from '../connections'
import { connById, connect, db, disconnect, editConnection, live, loadChildren, nodeId, openObjectTab } from '../store'

const props = defineProps<{ connId: string }>()
const conn = computed(() => connById(props.connId))
const st = computed(() => live(props.connId))
const roots = computed(() => db.nodes[nodeId(props.connId, [])])

function openDatabase(path: string[], name: string): void {
  if (conn.value?.kind === 'mongodb') {
    db.expanded[nodeId(props.connId, path)] = true
    db.selected = nodeId(props.connId, path)
    void loadChildren(props.connId, path)
  } else openObjectTab(props.connId, path, name)
}

const source = computed(() => {
  const c = conn.value
  if (!c) return ''
  if (c.source === 'project') {
    const env = !c.envFile || c.envFile === '.env' ? 'Default' : c.envFile.replace(/^\.env\./, '')
    return `Kova project ${c.projectName ?? ''}, environment ${env} (${c.envFile ?? '.env'})`
  }
  return c.source === 'import' ? 'Imported connection' : 'Saved connection'
})
</script>

<template>
  <div v-if="conn" class="ct">
    <div class="kd-row ct-h">
      <span class="kd-sw" :style="{ background: colorCss(conn.color, conn.id) }" aria-hidden="true"></span>
      <h2>{{ conn.name }}</h2>
      <span v-if="conn.production" class="kd-tag err">production</span>
      <span v-if="st.status === 'connected'" class="kd-tag ok">connected</span>
      <span v-else-if="st.status === 'connecting'" class="kd-tag">connecting</span>
      <span v-else-if="st.status === 'error'" class="kd-tag err">connection failed</span>
      <span v-else class="kd-tag">not connected</span>
      <span class="kd-sp"></span>
      <button v-if="st.status === 'connected'" type="button" class="kd-btn sm" @click="disconnect(conn.id)">Disconnect</button>
      <button v-else type="button" class="kd-btn sm pri" :disabled="st.status === 'connecting'" @click="connect(conn.id)">
        <span v-if="st.status === 'connecting'" class="kd-spin" aria-hidden="true"></span>Connect
      </button>
      <button type="button" class="kd-btn sm" @click="editConnection(conn.id)">Edit connection</button>
    </div>

    <ErrorState
      v-if="st.status === 'error' && st.error" :error="st.error" :subject="conn.name" :context="`Connect to ${conn.name}`" :conn="conn"
      :test="st.test" :testing="st.testing" @retry="connect(conn.id)" @unlocked="connect(conn.id)"
    />
    <p v-else-if="st.status === 'connecting'" class="kd-help kd-row"><span class="kd-spin" aria-hidden="true"></span>Connecting to {{ address(conn) }}{{ conn.tunnel ? ` through ${conn.tunnel.host}` : '' }}…</p>

    <div class="kd-card ct-card">
      <div class="kd-hl-row"><span class="k">Server</span><span class="kd-sp"></span><span class="kd-mono v">{{ st.serverVersion ?? conn.serverVersion ?? kindLabel(conn.kind) }} · {{ address(conn) }}</span></div>
      <div v-if="conn.tunnel" class="kd-hl-row"><span class="k">SSH tunnel</span><span class="kd-sp"></span><span class="kd-mono v">{{ conn.tunnel.user }}@{{ conn.tunnel.host }}:{{ conn.tunnel.port }}</span></div>
      <div v-if="conn.kind !== 'sqlite'" class="kd-hl-row"><span class="k">User</span><span class="kd-sp"></span><span class="kd-mono v">{{ conn.user || 'none' }}{{ conn.hasPassword ? ' · password in keyring' : '' }}</span></div>
      <div class="kd-hl-row"><span class="k">Source</span><span class="kd-sp"></span><span class="v">{{ source }}</span></div>
      <div v-if="st.status === 'connected' && roots?.items" class="kd-hl-row ct-dbs">
        <span class="k">Databases</span><span class="kd-sp"></span>
        <span class="v">
          <template v-for="(n, i) in roots.items" :key="n.name">
            <button type="button" class="ct-link" @click="openDatabase(n.path, n.name)">{{ n.name }}</button><span v-if="n.name === conn.database" class="kd-faint"> (default)</span><span v-if="i < roots.items.length - 1">, </span>
          </template>
          <span v-if="!roots.items.length" class="kd-faint">none visible to {{ conn.user || 'this user' }}</span>
        </span>
      </div>
    </div>
    <p v-if="conn.production" class="kd-help kd-row"><Icon name="lock" :size="12" />Writes on this connection are locked until you unlock them for a few minutes.</p>
  </div>
</template>

<style scoped>
.ct { padding: 16px 18px; display: flex; flex-direction: column; gap: 14px; overflow: auto; min-height: 0; }
.ct-h h2 { margin: 0; font-size: 15px; font-weight: 600; }
.ct-card { max-width: 720px; }
.ct-card .k { color: var(--muted); }
.ct-card .v { text-align: right; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; user-select: text; }
.ct-dbs .v { white-space: normal; padding: 6px 0; }
.ct-link { border: 0; background: none; padding: 0; color: var(--accent); font: inherit; text-decoration: underline; text-underline-offset: 2px; }
.ct-link:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>
