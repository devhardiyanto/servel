<script setup lang="ts">
import '@/database/db.css'
import '@/database/nosql.css'
import { openEditor } from '@/editor/api'
import type { Project } from '@/types/mise'
import type { Connection } from '@/database/api'
import { address, kindLabel } from '@/database/connections'
import { db } from '@/database/store'
import SshPrompt from '@/database/components/SshPrompt.vue'
import EnvLinkDialog from '@/database/components/EnvLinkDialog.vue'
import ProjectConnectionDialog from '@/components/ProjectConnectionDialog.vue'
import { computed, ref } from 'vue'
import QueryPlanTree from '@/database/components/QueryPlanTree.vue'
import ConfirmDialog from '@/database/components/ConfirmDialog.vue'
import Modal from '@/database/components/Modal.vue'
import { useProjectDatabase } from '@/database/useProjectDatabase'
import UiButton from '@/components/ui/UiButton.vue'
import UiChip from '@/components/ui/UiChip.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiMenu from '@/components/ui/UiMenu.vue'
import { connectionMenu, sectionOptions, tableOptions, type ConnectionMenuAction, type DatabaseSection } from '@/database/projectDatabaseOptions'
import UiStatusNotice from '@/components/ui/UiStatusNotice.vue'
import UiTable from '@/components/ui/UiTable.vue'
import UiSegmented from '@/components/ui/UiSegmented.vue'
import EmptyState from '@/components/ui/EmptyState.vue'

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
const sections = computed(() => sectionOptions(!!table.value, !!(plan.value || planError.value || planLoading.value)))
const tableChoices = computed(() => tableOptions(tables.value))
const sourceColumns = [{ key: 'key', label: 'Variable', mono: true }, { key: 'value', label: 'Value', mono: true }, { key: 'source', label: 'Source' }]
const menuItems = computed(() => connectionMenu(!!selectedLink.value, switching.value || loading.value))
function onMenu(id: string): void {
  const action = id as ConnectionMenuAction
  if (action === 'edit') edit()
  else if (action === 'env') adding.value = true
  else if (action === 'manual') manual.value = true
  else emit('environment')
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
    <header class="pdb-head">
      <div class="pdb-row">
        <UiInput v-if="links.length" as="select" width="220px" aria-label="Connection" :model-value="connectionId"
          :options="links.map((entry) => ({ value: entry.id, label: entry.name }))" :disabled="switching || loading"
          @update:model-value="(id) => void switchTarget(id)" />
        <UiChip v-if="profile?.remote" tone="warn">Remote</UiChip>
        <UiChip v-if="profile?.guarded" :tone="locked ? 'err' : 'ok'">{{ locked ? 'Read-only' : 'Writes allowed for this tab' }}</UiChip>
        <span class="pdb-sp"></span>
        <UiButton v-if="profile?.guarded && locked && !awaitingConnection && !loading && !error" @click="confirmation = ''; unlockError = ''; unlockedDialog = true">Allow writes</UiButton>
        <UiButton v-else-if="profile?.guarded && !locked" variant="quiet" @click="lockWrites">Lock writes</UiButton>
        <UiMenu v-if="links.length" :items="menuItems" label="Connection actions" @select="onMenu" />
        <UiButton v-if="connection" variant="primary" @click="openDatabase">Open in Kova Database</UiButton>
      </div>
      <p v-if="connection" class="pdb-addr" :title="address(connection)">{{ kindLabel(connection.kind) }} · {{ address(connection) }}</p>
    </header>
    <details v-if="profile?.sources.length" class="pdb-sources" :open="awaitingConnection || undefined">
      <summary>Where this connection comes from</summary>
      <UiTable caption="Variables used by this connection" row-key="key" :columns="sourceColumns"
        :rows="profile.sources.map((source) => ({ key: source.key, value: source.value ?? 'Configured', source: source.source }))" />
    </details>
    <div v-if="awaitingConnection && connection" class="pdb-row">
      <UiButton variant="primary" @click="connectTarget">Connect to {{ profile?.environment === 'Manual' ? connection.name : profile?.environment }}</UiButton>
      <span v-if="profile?.remote" class="pdb-addr">This host is outside Kova.</span>
    </div>
    <p v-else-if="loading" class="pdb-addr" role="status">Loading connection…</p>
    <UiStatusNotice v-else-if="error" tone="err" title="Could not open the connection" :detail="error" retryable retry-label="Try again" @retry="connection ? connectTarget() : prepare()" />
    <EmptyState v-else-if="!connection" icon="database" title="No database linked to this project">
      Add one from the project env, or enter the connection details yourself.
      <template #actions>
        <UiButton variant="primary" @click="adding = true">Add connection from env…</UiButton>
        <UiButton @click="manual = true">Add connection manually…</UiButton>
      </template>
    </EmptyState>
    <template v-else>
      <div v-if="loadedStore === 'sql'" class="pdb-row">
        <UiSegmented label="Database view" :model-value="section" :options="sections" @update:model-value="(v) => (section = v as DatabaseSection)" />
        <UiInput v-if="tables.length && section !== 'query'" v-model="picked" as="select" width="220px" aria-label="Table" :options="tableChoices" />
        <span class="pdb-sp"></span>
        <UiButton v-if="section === 'query'" variant="quiet" @click="loadHistory">History</UiButton>
        <UiButton v-if="model" variant="quiet" @click="openEditor(project.path, model).catch((cause) => { unlockError = String(cause) })">Open model</UiButton>
      </div>
      <UiInput v-if="loadedStore === 'mongodb' && collections.length" v-model="collection" as="select" width="260px" aria-label="Collection"
        :options="collections.map((item) => ({ value: item.name, label: `${item.name} ${item.detail ?? ''}`.trim() }))" />
      <div v-if="loadedStore === 'sql' && section === 'plan'" class="project-db-plan">
        <p v-if="planLoading" role="status">Loading the estimated plan…</p>
        <UiStatusNotice v-else-if="planError" tone="err" title="Could not load the plan" :detail="planError" />
        <template v-else-if="plan">
          <div class="pdb-row"><p>Estimated execution plan · {{ plan.ms }} ms</p><span class="pdb-sp"></span>
            <UiButton variant="quiet" @click="emit('inspector')">Back to Inspector</UiButton>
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
        <EmptyState v-if="!component" icon="database" :title="loadedStore === 'mongodb' ? 'This database has no visible collections' : 'This database has no tables'" />
      </div>
    </template>
    <UiStatusNotice v-if="unlockError && !unlockedDialog" tone="err" title="Action failed" :detail="unlockError" />
    <p v-if="db.toast" class="pdb-addr" role="status">{{ db.toast.text }}</p>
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
.project-db { display: flex; flex-direction: column; gap: var(--space-3); min-width: 0; }
.pdb-head { display: flex; flex-direction: column; gap: var(--space-1); min-width: 0; }
.pdb-row { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; min-width: 0; }
.pdb-sp { flex: 1; }
.pdb-addr { margin: 0; color: var(--faint); font: var(--text-xs) var(--font-mono); overflow-wrap: anywhere; }
.pdb-sources > summary { cursor: pointer; color: var(--muted); font-size: var(--text-sm); padding: var(--space-1) 0; }
.project-db-child { display: flex; flex-direction: column; min-height: 370px; height: min(58vh, 680px); }
.project-db-plan { padding: 8px 10px; min-width: 0; overflow: auto; }
.project-db-plan pre { white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
