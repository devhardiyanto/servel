<script setup lang="ts">
// Ringkasan koneksi (KD-C6): server, asal, database. Gagal sambung tampil
// sebagai ErrorState dengan langkah yang gagal (KD-X2).
import { computed } from 'vue'
import ErrorState from './ErrorState.vue'
import Icon from './Icon.vue'
import { address, colorCss, kindLabel } from '../connections'
import { duplicate, remove, connById, connect, db, disconnect, editConnection, live, loadChildren, nodeId, openObjectTab } from '../store'

const props = defineProps<{ connId: string }>()
const conn = computed(() => connById(props.connId))
const overrides = computed(() => Object.entries(conn.value?.link?.overrides ?? {})
  .filter(([, value]) => value != null && value !== false).map(([name]) => name).join(', '))
const st = computed(() => live(props.connId))
const roots = computed(() => db.nodes[nodeId(props.connId, [])])

function openDatabase(path: string[], name: string): void {
  if (conn.value?.kind === 'mongodb') {
    db.expanded[nodeId(props.connId, path)] = true
    db.selected = nodeId(props.connId, path)
    void loadChildren(props.connId, path)
  } else openObjectTab(props.connId, path, name)
}

const missingExample = computed(() => conn.value?.link?.keys.host ?? conn.value?.link?.keys.url ?? '')

const source = computed(() => {
  const c = conn.value
  if (!c) return ''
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
      <button type="button" class="kd-btn sm quiet" @click="editConnection(conn.id)">Edit connection…</button>
    </div>

    <div v-if="conn.link && st.error?.kind === 'notFound'" class="kd-banner err" role="alert">
      <span class="bx">{{ st.error.message }}</span>
      <button class="kd-btn sm" @click="connect(conn.id)">Retry</button>
    </div>
    <ErrorState
      v-else-if="st.status === 'error' && st.error" :error="st.error" :subject="conn.name" :context="`Connect to ${conn.name}`" :conn="conn"
      :test="st.test" :testing="st.testing" @retry="connect(conn.id)" @unlocked="connect(conn.id)"
    />
    <p v-else-if="st.status === 'connecting'" class="kd-help kd-row"><span class="kd-spin" aria-hidden="true"></span>Connecting to {{ address(conn) }}{{ conn.tunnel ? ` through ${conn.tunnel.host}` : '' }}…</p>

    <div class="kd-card ct-card">
      <div class="kd-hl-row"><span class="k">Server</span><span class="kd-sp"></span><span class="kd-mono v">{{ st.serverVersion ?? conn.serverVersion ?? kindLabel(conn.kind) }} · {{ address(conn) }}</span></div>
      <div v-if="conn.tunnel" class="kd-hl-row"><span class="k">SSH tunnel</span><span class="kd-sp"></span><span class="kd-mono v">{{ conn.tunnel.user }}@{{ conn.tunnel.host }}:{{ conn.tunnel.port }}</span></div>
      <div v-if="conn.kind !== 'sqlite'" class="kd-hl-row"><span class="k">User</span><span class="kd-sp"></span><span class="kd-mono v">{{ conn.user || 'none' }}{{ !conn.link && conn.hasPassword ? ' · password in keyring' : '' }}</span></div>
      <template v-if="conn.link">
        <div class="kd-hl-row"><span class="k">Project</span><span class="kd-sp"></span>{{ conn.projectName || 'Missing project' }}</div>
        <div class="kd-hl-row"><span class="k">Source</span><span class="kd-sp"></span>{{ conn.link.source.kind === 'file' ? 'File' : 'Environment' }} · {{ conn.link.source.name }} · {{ conn.link.lines[0] === conn.link.lines[1] ? `line ${conn.link.lines[0]}` : `lines ${conn.link.lines.join(' to ')}` }}</div>
        <div class="kd-hl-row ct-keys"><span class="k">Keys</span><span class="kd-sp"></span>
          <code v-for="(key, index) in Object.values(conn.link.keys).filter(Boolean)" :key="index" class="kd-tag">{{ key }}</code>
        </div>
        <div v-if="overrides" class="kd-hl-row"><span class="k">Local overrides</span><span class="kd-sp"></span>{{ overrides }}</div>
        <div v-else class="kd-hl-row"><span class="k">Values</span><span class="kd-sp"></span>Read from the source every time you connect.</div>
        <div class="kd-hl-row"><span class="k">Production</span><span class="kd-sp"></span>{{ conn.production ? 'On · writes locked by default' : 'Off' }}</div>
      </template>
      <div v-else class="kd-hl-row"><span class="k">Source</span><span class="kd-sp"></span><span class="v">{{ source }}</span></div>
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
    <p v-if="conn.link && missingExample && st.status !== 'connected'" class="ct-note"><Icon name="warn" /><span>If a key disappears from the env, this connection shows "{{ missingExample }} is missing from {{ conn.link.source.name }}" with Edit connection, instead of connecting to a default host.</span></p>
    <div v-if="conn.link" class="kd-row ct-keys">
      <button type="button" class="kd-btn sm quiet" @click="duplicate(conn)">Copy values to a saved connection</button>
      <button type="button" class="kd-btn sm quiet" @click="remove(conn)">Remove from {{ conn.projectName || 'project' }}…</button>
    </div>
    <p v-if="conn.production"  class="kd-help kd-row"><Icon name="lock" :size="12" />Writes on this connection are locked until you unlock them for a few minutes.</p>
  </div>
</template>

<style scoped>
.ct { padding: 16px 18px; display: flex; flex-direction: column; gap: 14px; overflow: auto; min-height: 0; }
.ct-h h2 { margin: 0; font-size: 15px; font-weight: 600; }
.ct-keys { height: auto; flex-wrap: wrap; padding-block: 6px; }
.ct-note { display: flex; gap: 10px; margin: 0; padding: 9px 12px; border: 1px solid var(--border); border-radius: var(--radius-sm); font-size: 12px; color: var(--muted); }
.ct-note .kd-icon { flex: none; margin-top: 2px; }
.ct-keys code { font-family: var(--font-mono); font-weight: 400; color: var(--text); }
.ct-card .k { color: var(--muted); }
.ct-card .v { text-align: right; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; user-select: text; }
.ct-dbs .v { white-space: normal; padding: 6px 0; }
.ct-link { border: 0; background: none; padding: 0; color: var(--accent); font: inherit; text-decoration: underline; text-underline-offset: 2px; }
.ct-link:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>
