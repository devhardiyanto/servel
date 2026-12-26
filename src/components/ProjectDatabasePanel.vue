<script setup lang="ts">
import '@/database/db.css'
import '@/database/nosql.css'
import '@/database/tools.css'
import '@/database/structure.css'
import { openEditor } from '@/editor/api'
import type { Project } from '@/types/mise'
import type { Connection } from '@/database/api'
import { kindLabel } from '@/database/connections'
import { db } from '@/database/store'
import SshPrompt from '@/database/components/SshPrompt.vue'
import EnvLinkDialog from '@/database/components/EnvLinkDialog.vue'
import ProjectConnectionDialog from '@/components/ProjectConnectionDialog.vue'
import { computed, inject, ref } from 'vue'
import { SetViewKey } from '@/types/navigation'
import { useServices } from '@/composables/useServices'
import { kovaServiceFor } from '@/database/connectionFailure'
import { planRows } from '@/database/planView'
import SkeletonBox from '@/components/ui/SkeletonBox.vue'
import UiModal from '@/components/ui/UiModal.vue'
import UiBanner from '@/components/ui/UiBanner.vue'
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
const services = useServices()
const setView = inject(SetViewKey, () => {})
/** Koneksi gagal karena service Kova di port itu tidak berjalan. */
const stopped = computed(() => {
  const def = error.value ? kovaServiceFor(connection.value, services.definitions.value) : null
  return def && services.uiState.value[def.id]?.status !== 'running' ? def : null
})
const starting = ref(false)
async function startService(): Promise<void> {
  const def = stopped.value
  if (!def) return
  starting.value = true
  try {
    const r = await services.start([def.id])
    if (r.kind === 'started' || r.kind === 'already-running') await connectTarget()
    else error.value = `${def.name} did not start. Open Services to see why.`
  } finally {
    starting.value = false
  }
}
/** Kesimpulan rencana dalam satu kalimat, dari langkah yang membaca seluruh tabel. */
const planNote = computed(() => {
  const rows = plan.value ? planRows(plan.value.nodes) : []
  const scan = rows.find((r) => r.node.fullScan)?.node
  if (!scan) return null
  const sorts = rows.some((r) => r.node.largeSort)
  const read = scan.readRows ?? scan.actualRows
  return {
    node: planIndex(scan) ? scan : null,
    text: `The database reads ${read === null ? 'every row' : `all ${read.toLocaleString('en-US')} rows`}${scan.relation ? ` of ${scan.relation}` : ''}${sorts ? ', then sorts them' : ''}.`,
  }
})
const sections = computed(() => sectionOptions(!!table.value, !!(plan.value || planError.value || planLoading.value)))
const tableChoices = computed(() => tableOptions(tables.value))
defineExpose({ openDatabase, hasTarget: computed(() => !!connection.value && !switching.value) })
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
    <header v-if="links.length" class="pdb-row">
      <UiInput
        as="select" width="200px" aria-label="Connection" :model-value="connectionId" :disabled="loading || switching"
        :options="links.map((entry) => ({ value: entry.id, label: entry.name }))"
        @update:model-value="(id) => id !== connectionId && switchTarget(String(id))"
      />
      <span v-if="selectedLink" class="pdb-addr">{{ kindLabel(selectedLink.kind) }} · {{ selectedLink.source === 'saved' ? 'Manual' : 'Environment' }}</span>
      <UiChip v-if="selectedLink?.production" tone="warn">Production</UiChip>
      <UiChip v-if="profile?.remote" tone="warn">Remote</UiChip>
      <UiChip v-if="profile?.guarded" :tone="locked ? 'err' : 'ok'">{{ locked ? 'Read-only' : 'Writes allowed for this tab' }}</UiChip>
      <span class="pdb-sp"></span>
      <UiButton v-if="profile?.guarded && locked && !awaitingConnection && !loading && !error" @click="confirmation = ''; unlockError = ''; unlockedDialog = true">Allow writes</UiButton>
      <UiButton v-else-if="profile?.guarded && !locked" variant="quiet" @click="lockWrites">Lock writes</UiButton>
      <UiMenu :items="menuItems" label="Connection actions" @select="onMenu" />
    </header>
    <div v-if="awaitingConnection && connection" class="pdb-row">
      <UiButton variant="primary" @click="connectTarget">Connect to {{ connection.name }}</UiButton>
      <span v-if="profile?.remote" class="pdb-note">This host is outside Kova.</span>
    </div>
    <div v-else-if="loading" class="pdb-load" role="status" aria-busy="true">
      <span class="pdb-note">{{ connection ? `Reading ${connection.name}…` : 'Loading connection…' }}</span>
      <SkeletonBox v-for="n in 5" :key="n" width="100%" height="28px" />
    </div>
    <UiBanner v-else-if="stopped" tone="err" :title="`${stopped.name} on :${connection?.port} is not running`">
      {{ connection?.name }} needs it. Kova starts {{ stopped.name }}, then connects.
      <template #actions>
        <UiButton variant="quiet" @click="setView('services')">Services</UiButton>
        <UiButton variant="accent" :loading="starting" @click="startService">Start {{ stopped.name }}</UiButton>
      </template>
    </UiBanner>
    <UiBanner v-else-if="error && profile?.remote" tone="warn" :title="`${connection?.host} did not answer`">
      {{ error }} Check the VPN, or add an SSH tunnel to the connection.
      <template #actions>
        <UiButton variant="quiet" @click="edit">Edit connection…</UiButton>
        <UiButton variant="accent" @click="connectTarget">Try again</UiButton>
      </template>
    </UiBanner>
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
        <UiInput v-if="tables.length && section !== 'query' && section !== 'plan'" v-model="picked" as="select" width="220px" aria-label="Table" :options="tableChoices" />
        <span class="pdb-sp"></span>
        <UiButton v-if="section === 'query'" variant="quiet" @click="loadHistory">History</UiButton>
        <UiButton v-if="model && section !== 'plan'" variant="quiet" @click="openEditor(project.path, model).catch((cause) => { unlockError = String(cause) })">Open model</UiButton>
      </div>
      <UiInput v-if="loadedStore === 'mongodb' && collections.length" v-model="collection" as="select" width="260px" aria-label="Collection"
        :options="collections.map((item) => ({ value: item.name, label: `${item.name} ${/^\d+$/.test(item.detail ?? '') ? Number(item.detail).toLocaleString('en-US') : (item.detail ?? '')}`.trim() }))" />
      <div v-if="loadedStore === 'sql' && section === 'plan'" class="project-db-plan">
        <p v-if="planLoading" role="status">Loading the estimated plan…</p>
        <UiStatusNotice v-else-if="planError" tone="err" title="Could not load the plan" :detail="planError" />
        <template v-else-if="plan">
          <div class="pdb-row"><p>Estimated execution plan · {{ plan.ms }} ms</p><span class="pdb-sp"></span>
            <UiButton variant="quiet" @click="emit('inspector')">Back to Inspector</UiButton>
          </div>
          <UiBanner v-if="planNote" tone="warn" title="No index is used">
            {{ planNote.text }}
            <template v-if="planNote.node" #actions><UiButton variant="accent" @click="openIndex(planNote.node)">Suggest index</UiButton></template>
          </UiBanner>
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
    <UiModal :open="unlockedDialog" title="Allow writes in this tab?" size="sm" danger @close="unlockedDialog = false">
      <form id="pdb-unlock" class="pdb-form" @submit.prevent="unlock">
        <UiInput v-model="confirmation" mono data-autofocus :label="`Type ${profile?.environment} to continue`" autocomplete="off" />
        <span class="pdb-note">Permission ends when this tab closes or you switch connections.</span>
        <UiBanner v-if="unlockError" tone="err" title="Writes stay locked">{{ unlockError }}</UiBanner>
      </form>
      <template #footer>
        <UiButton size="md" @click="unlockedDialog = false">Cancel</UiButton>
        <UiButton type="submit" form="pdb-unlock" variant="danger" size="md" :disabled="confirmation !== profile?.environment">Allow writes</UiButton>
      </template>
    </UiModal>
    <ConfirmDialog v-if="db.dialog?.kind === 'confirm'" :title="db.dialog.title" :body="db.dialog.body" :action="db.dialog.action"
      :danger="db.dialog.danger" :type-text="db.dialog.typeText" @done="(ok) => { const dialog = db.dialog; db.dialog = null; if (dialog?.kind === 'confirm') dialog.resolve(ok) }" />
  </section>
</template>

<style scoped>
.project-db { display: flex; flex-direction: column; gap: var(--space-3); min-width: 0; }
.pdb-row { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; min-width: 0; }
.pdb-sp { flex: 1; }
.pdb-addr { margin: 0; color: var(--faint); font: var(--text-xs) var(--font-mono); overflow-wrap: anywhere; }
.project-db-child { display: flex; flex-direction: column; min-height: 380px; height: calc(100vh - 396px); }
.pdb-note { font-size: var(--text-xs); color: var(--muted); }
.pdb-load, .pdb-form { display: flex; flex-direction: column; gap: var(--space-2); }
.project-db-plan { padding: 8px 10px; min-width: 0; overflow: auto; }
.project-db-plan pre { white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
