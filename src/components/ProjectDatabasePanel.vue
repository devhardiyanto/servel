<script setup lang="ts">
import '@/database/db.css'
import '@/database/nosql.css'
import { openEditor } from '@/editor/api'
import type { Project } from '@/types/mise'
import type { Connection } from '@/database/api'
import { address, kindLabel } from '@/database/connections'
import { tableId, tableName } from '@/database/databaseTools'
import { db } from '@/database/store'
import SshPrompt from '@/database/components/SshPrompt.vue'
import EnvLinkDialog from '@/database/components/EnvLinkDialog.vue'
import ProjectConnectionDialog from '@/components/ProjectConnectionDialog.vue'
import { ref } from 'vue'
import QueryPlanTree from '@/database/components/QueryPlanTree.vue'
import ConfirmDialog from '@/database/components/ConfirmDialog.vue'
import Modal from '@/database/components/Modal.vue'
import { useProjectDatabase } from '@/database/useProjectDatabase'

const props = defineProps<{ project: Project }>()
const emit = defineEmits<{ environment: []; inspector: [] }>()
const {
  links, connectionId, adding, editing, selectedLink, linked, profile, connection, locked,
  tables, collections, picked, collection, table, model, loading, awaitingConnection, history,
  saveDraft, loadHistory, error, switching, unlockedDialog, confirmation, unlockError, section, plan,
  planSql, planIndex, openIndex, planError, planLoading, connectTarget, prepare, loadedStore,
  component, active, childKey, switchTarget, unlock, lockWrites, openDatabase, useSql, shortcuts,
} = useProjectDatabase(props)
/** Koneksi manual (tanpa env): baru = true, edit = koneksinya. */
const manual = ref<boolean | Connection>(false)
function edit(): void {
  if (selectedLink.value?.source === 'saved') manual.value = selectedLink.value
  else { editing.value = selectedLink.value; adding.value = true }
}
</script>

<template>
  <section class="kova-db project-db" aria-label="Project database" @keydown="shortcuts">
    <EnvLinkDialog v-if="adding" :existing="editing" :project-id="project.id" @saved="linked" @close="adding = false; editing = undefined" />
    <ProjectConnectionDialog
      v-if="manual" :project-id="project.id" :project-name="project.name" :existing="manual === true ? undefined : manual"
      @saved="(c, connect) => { manual = false; linked(c, connect) }" @close="manual = false"
    />
    <SshPrompt />
    <header class="dq-toolbar">
      <label v-if="links.length">Connection
        <select class="kd-input" :title="connection?.name" :value="connectionId" :disabled="switching || loading"
          @change="(event) => { const select = event.target as HTMLSelectElement; const id = select.value; select.value = connectionId; void switchTarget(id) }">
          <option v-for="entry in links" :key="entry.id" :value="entry.id">{{ entry.name }}</option>
        </select>
      </label>
      <button v-if="selectedLink" type="button" class="kd-btn sm" :disabled="switching || loading"
        @click="edit">Edit connection…</button>
      <button type="button" class="kd-btn sm" :disabled="switching || loading" @click="adding = true">Add connection from env…</button>
      <button type="button" class="kd-btn sm" :disabled="switching || loading" @click="manual = true">Add connection manually…</button>
      <span v-if="connection" class="kd-help" :title="address(connection)">{{ kindLabel(connection.kind) }} · {{ address(connection) }}</span>
      <span v-if="profile?.remote" class="kd-tag warn">Remote</span>
      <span v-if="profile?.guarded" class="kd-tag" :class="{ err: locked }">{{ locked ? 'Read-only' : 'Writes allowed for this tab' }}</span>
      <button v-if="profile?.guarded && locked && !awaitingConnection && !loading && !error" type="button" class="kd-btn sm" @click="confirmation = ''; unlockError = ''; unlockedDialog = true">Allow writes</button>
      <button v-else-if="profile?.guarded && !locked" type="button" class="kd-btn sm" @click="lockWrites">Lock writes</button>
      <span class="kd-sp"></span>
      <button type="button" class="kd-btn sm" @click="emit('environment')">Open Environment tab</button>
      <button type="button" class="kd-btn sm pri" :disabled="!connection" @click="openDatabase">Open in Kova Database</button>
    </header>
    <details v-if="profile?.sources.length" class="project-db-sources" :open="awaitingConnection || undefined">
      <summary>Where this connection comes from</summary>
      <table class="bd-grid"><thead><tr><th>Variable</th><th>Value</th><th>Source</th></tr></thead>
        <tbody><tr v-for="source in profile.sources" :key="source.key"><td>{{ source.key }}</td><td>{{ source.value ?? 'Configured' }}</td><td>{{ source.source }}</td></tr></tbody>
      </table>
    </details>
    <div v-if="awaitingConnection && connection" class="dq-toolbar">
      <button type="button" class="kd-btn sm pri" @click="connectTarget">Connect to {{ profile?.environment === 'Manual' ? connection.name : profile?.environment }}</button>
      <span v-if="profile?.remote" class="kd-help">This host is outside Kova.</span>
    </div>
    <p v-else-if="loading" class="dq-summary" role="status">Loading connection…</p>
    <div v-else-if="error" class="dq-notice" role="alert">
      <p>{{ error }}</p><button type="button" class="kd-btn sm" @click="connection ? connectTarget() : prepare()">Try again</button>
    </div>
    <p v-else-if="!connection" class="dq-summary">No database linked to this project. Add one from the project env, or enter the connection details manually.</p>
    <template v-else>
      <div v-if="loadedStore === 'sql'" class="dq-toolbar">
        <button v-for="view in ['data', 'query', 'structure'] as const" :key="view" type="button" class="kd-btn sm"
          :aria-pressed="section === view" :disabled="view === 'structure' && !table" @click="section = view">{{ { data: 'Data', query: 'Query', structure: 'Structure' }[view] }}</button>
        <button v-if="plan || planError || planLoading" type="button" class="kd-btn sm" :aria-pressed="section === 'plan'" @click="section = 'plan'">Explain</button>
        <label v-if="tables.length && section !== 'query'">Table
          <select v-model="picked" class="kd-input" aria-label="Table">
            <optgroup label="Tables"><option v-for="item in tables.filter((entry) => entry.kind === 'table')" :key="tableId(item)" :value="tableId(item)">{{ tableName(item) }}</option></optgroup>
            <optgroup v-if="tables.some((entry) => entry.kind === 'view')" label="Views"><option v-for="item in tables.filter((entry) => entry.kind === 'view')" :key="tableId(item)" :value="tableId(item)">{{ tableName(item) }}</option></optgroup>
          </select>
        </label>
        <button v-if="section === 'query'" type="button" class="kd-btn sm" @click="loadHistory">History</button>
        <button v-if="model" type="button" class="kd-btn sm" @click="openEditor(project.path, model).catch((cause) => { unlockError = String(cause) })">Open model</button>
      </div>
      <label v-if="loadedStore === 'mongodb' && collections.length" class="dq-toolbar">Collection
        <select v-model="collection" class="kd-input" aria-label="Collection">
          <option v-for="item in collections" :key="item.name" :value="item.name">{{ item.name }} {{ item.detail ?? '' }}</option>
        </select>
      </label>
      <div v-if="loadedStore === 'sql' && section === 'plan'" class="project-db-plan">
        <p v-if="planLoading" role="status">Loading the estimated plan…</p>
        <p v-else-if="planError" class="dq-notice" role="alert">{{ planError }}</p>
        <template v-else-if="plan">
          <div class="kd-row"><p>Estimated execution plan · {{ plan.ms }} ms</p>
            <button type="button" class="kd-btn sm quiet" @click="emit('inspector')">Back to Inspector</button>
          </div>
          <pre>{{ planSql }}</pre>
          <QueryPlanTree :nodes="plan.nodes"  :can-suggest="(node) => !!planIndex(node)" @suggest="openIndex" />
          <details><summary>Raw output</summary><pre>{{ plan.raw }}</pre></details>
        </template>
      </div>
      <div v-else class="project-db-child">
        <KeepAlive :key="connection.id" :max="8">
          <component v-if="component && active" :is="component" :key="childKey" :tab="active"
            @structure="section = 'structure'" @data="section = 'data'" @query="useSql" @draft="saveDraft" />
        </KeepAlive>
        <p v-if="!component" class="dq-summary">{{ loadedStore === 'mongodb' ? 'This database has no visible collections.' : 'This database has no tables.' }}</p>
      </div>
    </template>
    <p v-if="unlockError && !unlockedDialog" class="dq-notice" role="alert">{{ unlockError }}</p>
    <p v-if="db.toast" class="dq-summary" role="status">{{ db.toast.text }}</p>
    <Modal v-if="history" title="Project query history" @close="history = null">
      <div class="kd-dbody">
        <p v-if="!history.length">No queries for this connection.</p>
        <div v-for="(entry, index) in history.slice(0, 100)" :key="index" class="dq-toolbar">
          <code>{{ entry.sql }}</code><button type="button" class="kd-btn sm" @click="useSql(entry.sql); history = null">Open query</button>
        </div>
      </div>
    </Modal>
    <Modal v-if="unlockedDialog" title="Allow writes in this tab" @close="unlockedDialog = false">
      <form class="kd-dbody" @submit.prevent="unlock">
        <label class="kd-f">Type {{ profile?.environment }} to continue
          <input v-model="confirmation" class="kd-input" data-autofocus autocomplete="off" />
        </label>
        <p class="kd-help">Permission ends when this tab closes or you switch connections.</p>
        <p v-if="unlockError" role="alert">{{ unlockError }}</p>
        <button type="submit" class="kd-btn sm danger" :disabled="confirmation !== profile?.environment">Allow writes</button>
      </form>
    </Modal>
    <ConfirmDialog v-if="db.dialog?.kind === 'confirm'" :title="db.dialog.title" :body="db.dialog.body" :action="db.dialog.action"
      :danger="db.dialog.danger" :type-text="db.dialog.typeText" @done="(ok) => { const dialog = db.dialog; db.dialog = null; if (dialog?.kind === 'confirm') dialog.resolve(ok) }" />
  </section>
</template>

<style scoped>
.project-db { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
.project-db-child { display: flex; flex-direction: column; min-height: 370px; height: min(58vh, 680px); }
.project-db-sources, .project-db-plan { padding: 8px 10px; min-width: 0; overflow: auto; }
.project-db-plan pre { white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
