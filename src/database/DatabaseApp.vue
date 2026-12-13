<script setup lang="ts">
// Jendela Kova Database (milestone BB): title bar dengan menu, sidebar
// koneksi dan pohon objek, tab (Welcome, koneksi, database, tabel, Search),
// status bar. Pintasan: Ctrl N, Ctrl P, F5, Ctrl S, Ctrl W, Esc.
import './db.css'
import './nosql.css'
import { computed, onBeforeUnmount, onMounted, ref, KeepAlive } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import MenuBar from '@/editor/MenuBar.vue'
import QuickPick, { type PickItem } from '@/editor/QuickPick.vue'
import type { MenuDef, ShellCmd } from '@/editor/menus'
import { chord } from '@/editor/keys'
import { showMain } from '@/editor/api'
import ConnectionTree from './components/ConnectionTree.vue'
import WelcomeTab from './components/WelcomeTab.vue'
import ConnectionTab from './components/ConnectionTab.vue'
import ObjectTab from './components/ObjectTab.vue'
import EnvLinkDialog from './components/EnvLinkDialog.vue'
import FindDataTab from './components/FindDataTab.vue'
import { asDbError, dbEnvMigrate, type Connection } from './api'
import SearchTab from './components/SearchTab.vue'
import QuerySidebar from './components/QuerySidebar.vue'
import QueryFileRunner from './components/QueryFileRunner.vue'
import { openSqlFile } from './queryFiles'
import QueryTab from './components/QueryTab.vue'
import DatabaseSettings from './components/DatabaseSettings.vue'
import { shortcutIds, shortcutKey, shortcuts, type Shortcut } from './databaseShortcuts'
import { loadQueryPreferences, queryPreferences } from './queryState'
import StructureTab from './components/StructureTab.vue'
import DiagramTab from './components/DiagramTab.vue'
import SchemaDiffTab from './components/SchemaDiffTab.vue'
import DataCompareTab from './components/DataCompareTab.vue'
import TransferTab from './components/TransferTab.vue'
import TabularImportTab from './components/TabularImportTab.vue'
import DatabaseDumpTab from './components/DatabaseDumpTab.vue'
import RedisTab from './components/RedisTab.vue'
import MongoTab from './components/MongoTab.vue'
import TableTab from './components/TableTab.vue'
import ConnectionDialog from './components/ConnectionDialog.vue'
import ImportModal from './components/ImportModal.vue'
import ConfirmDialog from './components/ConfirmDialog.vue'
import ProductionLockDialog from './components/ProductionLockDialog.vue'
import Modal from './components/Modal.vue'
import LockChip from './components/LockChip.vue'
import Icon from './components/Icon.vue'
import { colorCss, isBrowsable, kindLabel, matchesConnection } from './connections'
import {
  openFindData, openConnectionTab, disconnect, upsertConnection, activeTab, closeDialog, closeTab, connById, currentConn, db, live, loadConnections, openSearchTab, openQueryTab, openDatabaseTool, openDatabaseSettings, openStructure, refreshConnection, selectConnection, startClock,
  tabCommands, toast, type TabCommands,
} from './store'
import { hitWhere, openHit, useObjectSearch } from './useSearch'

const tree = ref<InstanceType<typeof ConnectionTree> | null>(null)
const view = ref<'connections' | 'search' | 'history' | 'snippets'>('connections')

// --- Ctrl P: koneksi dan objek -------------------------------------------------
const quickOpen = ref(false)
const runner = ref(false)
const inspectingSql = ref(false)
const quickText = ref('')
const quickSearch = useObjectSearch(quickText)
const quickItems = computed<PickItem[]>(() => {
  const q = quickText.value
  const conns: PickItem[] = db.connections.filter((c) => matchesConnection(c, q)).slice(0, q ? 8 : 20)
    .map((c) => ({ id: `c:${c.id}`, kind: 'connection', label: c.name, detail: `${kindLabel(c.kind)} · ${c.host || c.database}`, run: () => selectConnection(c.id) }))
  const hits: PickItem[] = quickSearch.results.value.slice(0, 60).map((r) => ({
    id: `h:${r.connId}:${r.hit.path.join('/')}`, kind: r.hit.kind === 'routine' ? 'function' : r.hit.kind, label: r.hit.match, detail: hitWhere(r), run: () => openHit(r),
  }))
  return [...conns, ...hits]
})
function openQuick(): void {
  quickText.value = ''
  quickOpen.value = true
}
function pickQuick(it: PickItem): void {
  quickOpen.value = false
  void it.run?.()
}

// --- perintah dan menu ------------------------------------------------------------
const tab = computed(() => activeTab())
const cmds = () => tabCommands.get(db.active)

function newConnection(): void { db.dialog = { kind: 'new' } }
function importConnections(): void { db.dialog = { kind: 'import' } }
function refresh(): void {
  const c = cmds()
  if (c?.refresh) { c.refresh(); return }
  const conn = currentConn()
  if (conn && live(conn.id).status === 'connected') { void refreshConnection(conn.id); return }
  void loadConnections()
}
function needTable(fn: Exclude<keyof TabCommands, 'pending'>): void {
  const f = cmds()?.[fn]
  if (f) f()
  else toast('Open a table first.')
}

const baseCommands: ShellCmd[] = [
  { label: 'File: Database settings', run: openDatabaseSettings },
  { label: 'File: Open SQL file…', keys: 'Ctrl O', run: () => openSqlFile() },
  { label: 'Tools: Find data…', keys: 'Ctrl Shift F', run: () => openFindData(cur.value?.id, curDb.value) },
  { label: 'File: Add connection from env…', run: () => { db.dialog = { kind: 'env' } } },
  { label: 'Tools: Run SQL file…', run: () => { runner.value = true; inspectingSql.value = false } },
  { label: 'Tools: Schema diff', run: () => openDatabaseTool('schemaDiff') },
  { label: 'Tools: Data compare', run: () => openDatabaseTool('dataCompare') },
  { label: 'Tools: Data transfer', run: () => openDatabaseTool('transfer') },
  { label: 'Tools: Database export', run: () => openDatabaseTool('databaseDump') },
  { label: 'File: New query', keys: 'Ctrl T', run: () => openQueryTab() },
  { label: 'File: New Connection…', keys: 'Ctrl N', run: newConnection },
  { label: 'File: Import Connections…', run: importConnections },
  { label: 'File: Export Table…', run: () => needTable('exportData') },
  { label: 'File: Close Tab', keys: 'Ctrl W', run: () => closeTab(db.active) },
  { label: 'File: Show Kova Main Window', run: () => void showMain() },
  { label: 'Edit: Save Changes', keys: 'Ctrl S', run: () => needTable('save') },
  { label: 'Edit: Discard Changes', run: () => needTable('discard') },
  { label: 'Edit: Add Row', run: () => needTable('addRow') },
  { label: 'Edit: Delete Selected Rows', keys: 'Delete', run: () => needTable('deleteRows') },
  { label: 'View: Search Objects…', keys: 'Ctrl P', run: openQuick },
  { label: 'View: Search Tab', run: () => { view.value = 'search'; openSearchTab() } },
  { label: 'View: Connections', run: () => { view.value = 'connections'; tree.value?.focusTree() } },
  { label: 'View: Filter Sidebar', run: () => tree.value?.focusFilter() },
  { label: 'View: Refresh', keys: 'F5', run: refresh },
  { label: 'Help: Keyboard Shortcuts', run: () => { db.dialog = { kind: 'shortcuts' } } },
  { label: 'Help: Show Kova Main Window', run: () => void showMain() },
]
const queryCommands: ShellCmd[] = [
  { label: 'File: Save SQL file', keys: 'Ctrl S', run: () => cmds()?.save?.() },
  { label: 'Query: Run', keys: 'Ctrl Enter', run: () => cmds()?.runQuery?.() },
  { label: 'Query: Run selection', run: () => cmds()?.runSelection?.() },
  { label: 'Query: Run all', run: () => cmds()?.runAll?.() },
  { label: 'Query: Format SQL', keys: 'Shift Alt F', run: () => cmds()?.formatQuery?.() },
  { label: 'Query: Explain', run: () => cmds()?.explainQuery?.() },
  { label: 'Query: Preview changes', run: () => cmds()?.previewQuery?.() },
]
const displayShortcut = (id: Shortcut) => shortcutKey(id, queryPreferences.value.shortcuts).split('+').join(' ')
const menuShortcuts: Record<string, Shortcut> = {
  'File: New query': 'newQuery', 'View: Search Objects…': 'search',
  'Query: Run': 'run', 'Query: Format SQL': 'format', 'Query: Run selection': 'selection', 'Query: Explain': 'explain',
}
const commands = computed(() => {
  const items = tab.value.kind === 'query' ? [...baseCommands.filter((item) => !item.label.startsWith('Edit:')), ...queryCommands] : baseCommands
  return items.map((item) => menuShortcuts[item.label] ? { ...item, keys: displayShortcut(menuShortcuts[item.label]) } : item)
})
const MENUS: MenuDef[] = [
  { id: 'file', label: 'File', mnemonic: 'f', items: ['File: New query', 'File: Open SQL file…', 'File: Save SQL file', 'File: Database settings', 'File: New Connection…', 'File: Add connection from env…', 'File: Import Connections…', '-', 'File: Export Table…', '-', 'File: Close Tab', '-', 'File: Show Kova Main Window'] },
  { id: 'edit', label: 'Edit', mnemonic: 'e', items: ['Edit: Save Changes', 'Edit: Discard Changes', '-', 'Edit: Add Row', 'Edit: Delete Selected Rows'] },
  { id: 'view', label: 'View', mnemonic: 'v', items: ['View: Search Objects…', 'View: Search Tab', 'View: Connections', 'View: Filter Sidebar', '-', 'View: Refresh'] },
  { id: 'query', label: 'Query', mnemonic: 'q', items: ['Query: Run', 'Query: Run selection', 'Query: Run all', '-', 'Query: Format SQL', 'Query: Explain', 'Query: Preview changes'] },
  { id: 'tools', label: 'Tools', mnemonic: 't', items: ['Tools: Find data…', 'Tools: Run SQL file…', 'Tools: Schema diff', 'Tools: Data compare', 'Tools: Data transfer', 'Tools: Database export'] },
  { id: 'help', label: 'Help', mnemonic: 'h', items: ['Help: Keyboard Shortcuts', 'Help: Show Kova Main Window'] },
]
const fixedShortcuts: [string, string][] = [
  ['Ctrl Shift F', 'Find data'], ['Ctrl F', 'Search table rows'], ['F3 / Shift F3', 'Next / previous match'],
  ['Ctrl O', 'Open SQL file'], ['Ctrl N', 'New connection'], ['F5', 'Refresh the tab or the connection'],
  ['Ctrl S', 'Save the SQL file or preview grid edits'], ['Ctrl W', 'Close tab'], ['Esc', 'Close a dialog or panel'],
  ['Enter, F2', 'Edit the cell'], ['Space', 'Open the cell panel'], ['Delete', 'Mark selected rows for delete'],
  ['Shift click header', 'Sort by more columns'], ['Shift F10', 'Context menu in the sidebar and grid header'], ['Alt, F10', 'Menu bar'],
]

const SHORTCUTS = computed(() => [
  ...shortcutIds.map((id) => [displayShortcut(id), shortcuts[id].label]),
  ...fixedShortcuts,
])

function onKey(e: KeyboardEvent): void {
  if (e.defaultPrevented) return
  const k = chord(e)
  const modal = !!document.querySelector('.ke-scrim')
  if (modal && k !== 'Ctrl+S') return
  const bindings = queryPreferences.value.shortcuts
  if (k === 'Ctrl+D' && tab.value.kind === 'table' && tab.value.table?.kind === 'table' && tab.value.connId) {
    e.preventDefault()
    openStructure(tab.value.connId, tab.value.table)
    return
  }
  const map: Record<string, () => void> = {
    'Ctrl+Shift+F': () => openFindData(cur.value?.id, curDb.value),
    'Ctrl+N': newConnection,
    'Ctrl+O': () => { void openSqlFile() },
    [shortcutKey('selection', bindings)]: () => cmds()?.runSelection?.(),
    [shortcutKey('explain', bindings)]: () => cmds()?.explainQuery?.(),
    [shortcutKey('results', bindings)]: () => cmds()?.toggleResults?.(),
    [shortcutKey('run', bindings)]: () => cmds()?.runQuery?.(),
    [shortcutKey('format', bindings)]: () => cmds()?.formatQuery?.(),
    [shortcutKey('newQuery', bindings)]: () => openQueryTab(),
    [shortcutKey('search', bindings)]: openQuick,
    'F5': refresh,
    'Ctrl+R': refresh,
    'Ctrl+S': () => { if (!modal) cmds()?.save?.() },
    'Ctrl+W': () => void closeTab(db.active),
  }
  const f = map[k]
  if (f) { e.preventDefault(); f() }
}

function tabKey(e: KeyboardEvent, i: number): void {
  const n = db.tabs.length
  let j = -1
  if (e.key === 'ArrowRight') j = (i + 1) % n
  else if (e.key === 'ArrowLeft') j = (i - 1 + n) % n
  else if (e.key === 'Delete') { e.preventDefault(); void closeTab(db.tabs[i].id); return }
  if (j < 0) return
  e.preventDefault()
  db.active = db.tabs[j].id
  ;(document.querySelectorAll<HTMLElement>('.da-tabs [role="tab"]')[j])?.focus()
}

function tabIcon(kind: string): string {
  return kind === 'table' ? 'table' : kind === 'search' || kind === 'findData' ? 'search' : kind === 'object' ? 'schema' : 'db'
}

// --- status bar ------------------------------------------------------------------
const cur = computed(() => currentConn())
const curLive = computed(() => (cur.value ? live(cur.value.id) : null))
const curDb = computed(() => tab.value.queryDatabase || (tab.value.table?.database ?? tab.value.path?.[0] ?? cur.value?.database ?? ''))

let stopClock: (() => void) | null = null
async function linkSaved(c: Connection) {
  closeDialog()
  if (db.live[c.id]) await disconnect(c.id)
  delete db.locks[c.id]
  upsertConnection(c)
  db.selected = c.id
  openConnectionTab(c.id)
}
let offLinks: UnlistenFn | null = null
let offSelect: UnlistenFn | null = null
onMounted(async () => {
  window.addEventListener('keydown', onKey)
  stopClock = startClock()
  void loadQueryPreferences().catch((e) => toast(String(e)))
  try {
    const count = await dbEnvMigrate()
    if (count > 0) toast(`Project connections now come from the env lines you choose. Kova linked ${count} existing ones.`)
  } catch (cause) { toast(asDbError(cause).message) }
  await loadConnections()
  const initial = new URLSearchParams(location.search).get('conn')
  if (initial) void selectConnection(initial)
  try {
    offLinks = await listen('kova-db-links-changed', () => void loadConnections())
    offSelect = await listen<string>('kova-db-select', (e) => void selectConnection(e.payload))
  } catch {
    // Di luar Tauri (pratinjau): tanpa event.
  }
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
  stopClock?.()
  offSelect?.()
  offLinks?.()
})

function confirmDone(ok: boolean): void {
  const d = db.dialog
  db.dialog = null
  if (d?.kind === 'confirm') d.resolve(ok)
}
function unlockDone(ok: boolean): void {
  const d = db.dialog
  db.dialog = null
  if (d?.kind === 'unlock') d.resolve(ok)
}
</script>

<template>
  <div class="da" :class="{ 'bs-light': queryPreferences.theme === 'light' }" :style="{ '--db-font-size': queryPreferences.fontSize + 'px' }">
    <header class="da-top">
      <svg class="da-logo" viewBox="0 0 20 20" width="18" height="18" aria-hidden="true">
        <rect width="20" height="20" rx="5" fill="#262a32" />
        <path d="M7 4.5v11M7 10.5l6-6" stroke="#e9eaee" stroke-width="2" stroke-linecap="round" fill="none" />
        <path d="M9.2 8.5L13.5 15.5" stroke="#6fc3ea" stroke-width="2" stroke-linecap="round" fill="none" />
      </svg>
      <span class="da-app">Kova Database</span>
      <MenuBar :commands="commands" :menus="tab.kind === 'query' ? MENUS : MENUS.filter((menu) => menu.id !== 'query')" @quick="openQuick" />
      <div class="da-center">
        <button type="button" class="da-cc" aria-label="Search connections and objects (Ctrl P)" @click="openQuick">
          <Icon name="search" /><span>Search connections and tables</span><span class="kd-sp"></span><kbd>{{ displayShortcut('search') }}</kbd>
        </button>
      </div>
      <span v-if="cur" class="da-cur">
        <span class="kd-sw" :style="{ background: colorCss(cur.color, cur.id) }" aria-hidden="true"></span>
        <b>{{ cur.name }}</b><span v-if="curDb" class="kd-faint">{{ curDb }}</span>
        <span v-if="cur.production" class="kd-tag err">production</span>
        <LockChip v-if="cur.production" :conn-id="cur.id" compact />
      </span>
    </header>

    <nav class="da-act" aria-label="Views">
      <button type="button" aria-label="Connections" title="Connections" :aria-pressed="view === 'connections'" @click="view = 'connections'; tree?.focusTree()"><Icon name="db" :size="16" /></button>
      <button type="button" aria-label="Search objects" title="Search objects" :aria-pressed="view === 'search'" @click="view = 'search'; openSearchTab()"><Icon name="search" :size="16" /></button>
      <button type="button" aria-label="Query history" title="Query history" :aria-pressed="view === 'history'" @click="view = 'history'"><Icon name="clock" :size="16" /></button>
      <button type="button" aria-label="Snippets" title="Snippets" :aria-pressed="view === 'snippets'" @click="view = 'snippets'"><Icon name="bookmark" :size="16" /></button>
      <span class="kd-sp"></span>
      <button type="button" aria-label="Database settings" title="Database settings" :aria-pressed="tab.kind === 'settings'" @click="openDatabaseSettings"><Icon name="settings" :size="16" /></button>
    </nav>

    <QuerySidebar v-if="view === 'history' || view === 'snippets'" :view="view" />
    <ConnectionTree v-else ref="tree" @new-connection="newConnection" @import-connections="importConnections" />

    <main class="da-main">
      <div class="da-tabs" role="tablist" aria-label="Open tabs">
        <div v-for="(t, i) in db.tabs" :key="t.id" class="da-tab" :class="{ on: t.id === db.active, prod: t.connId && connById(t.connId)?.production }">
          <button
            type="button" role="tab" class="tl" :aria-selected="t.id === db.active" :tabindex="t.id === db.active ? 0 : -1" :aria-controls="`panel-${i}`"
            @click="db.active = t.id" @keydown="tabKey($event, i)" @auxclick.prevent="$event.button === 1 && closeTab(t.id)"
          >
            <Icon :name="tabIcon(t.kind)" />
            <span>{{ t.title }}</span>
            <span v-if="t.connId && connById(t.connId)?.production" class="kd-tag err">production</span>
            <span v-if="db.pending[t.id]" class="dot" :title="`${db.pending[t.id]} unsaved changes`">●</span>
          </button>
          <button type="button" class="x" :aria-label="`Close ${t.title}`" tabindex="-1" @click="closeTab(t.id)"><Icon name="x" :size="12" /></button>
        </div>
        <button type="button" class="kd-btn quiet sm dq-add" aria-label="New query tab" :title="`New query (${displayShortcut('newQuery')})`" @click="openQueryTab()">+</button>
      </div>
      <div :id="`panel-${db.tabs.indexOf(tab)}`" class="da-panel" role="tabpanel" :aria-label="tab.title">
        <KeepAlive :max="12">
          <WelcomeTab v-if="tab.kind === 'welcome'" key="welcome" @new-connection="newConnection" @import-connections="importConnections" />
          <ConnectionTab v-else-if="tab.kind === 'connection'" :key="tab.id" :conn-id="tab.connId!" />
          <ObjectTab v-else-if="tab.kind === 'object'" :key="tab.id" :tab-id="tab.id" :conn-id="tab.connId!" :path="tab.path!" :title="tab.title" />
          <FindDataTab v-else-if="tab.kind === 'findData'" :key="tab.id" :tab="tab" />
          <SearchTab v-else-if="tab.kind === 'search'" key="search" />
          <QueryTab v-else-if="tab.kind === 'query'" :key="tab.id" :tab="tab" />
          <DatabaseSettings v-else-if="tab.kind === 'settings'" key="db-settings" />
          <StructureTab v-else-if="tab.kind === 'structure'" :key="tab.id" :tab="tab" />
          <DiagramTab v-else-if="tab.kind === 'diagram'" :key="tab.id" :tab="tab" />
          <SchemaDiffTab v-else-if="tab.kind === 'schemaDiff'" :key="tab.id" :tab="tab" />
          <DataCompareTab v-else-if="tab.kind === 'dataCompare'" :key="tab.id" :tab="tab" />
          <TransferTab v-else-if="tab.kind === 'transfer'" :key="tab.id" :tab="tab" />
          <TabularImportTab v-else-if="tab.kind === 'tabularImport'" :key="tab.id" :tab="tab" />
          <DatabaseDumpTab v-else-if="tab.kind === 'databaseDump'" :key="tab.id" :tab="tab" />
          <RedisTab v-else-if="tab.kind === 'redis'" :key="tab.id" :tab="tab" />
          <MongoTab v-else-if="tab.kind === 'mongo'" :key="tab.id" :tab="tab" />
          <TableTab v-else-if="tab.kind === 'table'" :key="tab.id" :tab="tab" />
        </KeepAlive>
      </div>
    </main>

    <footer class="da-st">
      <template v-if="cur">
        <span class="it"><span class="kd-sw" :style="{ background: colorCss(cur.color, cur.id) }" aria-hidden="true"></span>{{ cur.name }}</span>
        <span class="it">{{ curLive?.serverVersion ?? cur.serverVersion ?? kindLabel(cur.kind) }}</span>
        <span v-if="curDb" class="it">{{ curDb }}</span>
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

    <EnvLinkDialog v-if="db.dialog?.kind === 'env'" :project-id="db.dialog.projectId" :existing="db.dialog.existing" @saved="linkSaved" @close="closeDialog" />
    <ConnectionDialog
      v-if="db.dialog?.kind === 'new' || db.dialog?.kind === 'edit'" :edit-id="db.dialog.kind === 'edit' ? db.dialog.connId : null"
      :section="db.dialog.kind === 'edit' ? db.dialog.section : 'general'" @close="closeDialog"
    />
    <ImportModal v-else-if="db.dialog?.kind === 'import'" @close="closeDialog" />
    <ConfirmDialog
      v-else-if="db.dialog?.kind === 'confirm'" :title="db.dialog.title" :body="db.dialog.body" :action="db.dialog.action" :danger="db.dialog.danger"
      :type-text="db.dialog.typeText" @done="confirmDone"
    />
    <ProductionLockDialog v-else-if="db.dialog?.kind === 'unlock'" :conn-id="db.dialog.connId" @done="unlockDone" />
    <Modal v-else-if="db.dialog?.kind === 'shortcuts'" title="Keyboard shortcuts" width="520px" @close="closeDialog">
      <div class="kd-dbody">
        <table class="da-keys">
          <tbody><tr v-for="[k, d] in SHORTCUTS" :key="k"><td><kbd>{{ k }}</kbd></td><td>{{ d }}</td></tr></tbody>
        </table>
      </div>
    </Modal>

    <QueryFileRunner v-if="runner" v-show="!db.dialog && !inspectingSql" :visible="!db.dialog && !inspectingSql"
      @close="runner = false; inspectingSql = false" @inspect="inspectingSql = true" />
    <QuickPick
      v-if="quickOpen" v-model="quickText" :items="quickItems" label="Search connections and objects" placeholder="Connection, table, column, view or function"
      :busy="quickSearch.busy.value" :empty="quickText.trim() ? 'No connection or object matches. Only open connections are searched.' : 'Type to search.'"
      @pick="pickQuick" @close="quickOpen = false"
    />

    <Modal v-if="db.sshPrompt" title="Trust this SSH host?" role="alertdialog" width="520px"
      describedby="ssh-host-prompt" @close="db.sshPrompt.answer(false)">
      <div id="ssh-host-prompt" class="kd-dbody">
        <span>Verify the fingerprint with the server administrator before saving it to ~/.ssh/known_hosts.</span>
        <code class="kd-mono ssh-key">{{ db.sshPrompt.host.host }} (port {{ db.sshPrompt.host.port }})</code>
        <code class="kd-mono ssh-key">{{ db.sshPrompt.host.fingerprint }}</code>
      </div>
      <template #foot>
        <span class="kd-sp"></span>
        <button type="button" class="kd-btn quiet" data-autofocus @click="db.sshPrompt?.answer(false)">Cancel</button>
        <button type="button" class="kd-btn pri" @click="db.sshPrompt?.answer(true)">Trust and save</button>
      </template>
    </Modal>

    <div class="da-toast-wrap" role="status" aria-live="polite">
      <div v-if="db.toast" class="da-toast">
        <span>{{ db.toast.text }}</span>
        <button v-if="db.toast.action" type="button" class="kd-btn sm" @click="db.toast.action.run(); db.toast = null">{{ db.toast.action.label }}</button>
        <button type="button" class="kd-ib" aria-label="Dismiss" @click="db.toast = null"><Icon name="x" :size="12" /></button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ssh-key { user-select: text; overflow-wrap: anywhere; }
.da { height: 100%; display: grid; grid-template-columns: 44px 268px minmax(0, 1fr); grid-template-rows: 34px minmax(0, 1fr) 24px; color: var(--text); font: 400 13px/1.45 var(--font-sans); background: var(--bg); }
.da-top { grid-column: 1 / 4; display: flex; align-items: center; gap: 8px; padding: 0 10px; min-width: 0; border-bottom: 1px solid var(--border); background: var(--surface); }
.da-logo { flex: none; }
.da-app { font-weight: 600; font-size: 12px; white-space: nowrap; }
.da-center { flex: 1; min-width: 0; display: flex; justify-content: center; }
.da-cc { width: min(340px, 100%); height: 24px; display: flex; align-items: center; gap: 8px; padding: 0 6px 0 10px; border-radius: 6px; border: 1px solid var(--border-strong); background: var(--bg); color: var(--muted); font: 12px var(--font-sans); overflow: hidden; white-space: nowrap; }
.da-cc:hover { color: var(--text); }
.da-cc:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.da-cur { display: inline-flex; align-items: center; gap: 7px; font-size: 12px; white-space: nowrap; min-width: 0; overflow: hidden; }
.da-act { grid-row: 2; display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 6px 0; border-right: 1px solid var(--border); background: var(--surface); }
.da-act button { width: 34px; height: 34px; border: 0; border-radius: 6px; background: none; color: var(--muted); display: flex; align-items: center; justify-content: center; position: relative; }
.da-act button:hover, .da-act button[aria-pressed="true"] { background: var(--surface2); color: var(--text); }
.da-act button[aria-pressed="true"]::before { content: ""; position: absolute; left: -5px; top: 8px; bottom: 8px; width: 2px; border-radius: 2px; background: var(--text); }
.da-act button:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.da-main { grid-row: 2; display: flex; flex-direction: column; min-width: 0; min-height: 0; }
.da-tabs { height: 34px; flex: none; display: flex; align-items: stretch; background: var(--surface); border-bottom: 1px solid var(--border); overflow-x: auto; scrollbar-width: thin; }
.da-tab { display: flex; align-items: center; gap: 2px; padding: 0 6px 0 0; flex: none; border-right: 1px solid var(--border); color: var(--muted); }
.da-tab.on { background: var(--bg); color: var(--text); box-shadow: inset 0 2px 0 var(--accent); }
.da-tab.on.prod { box-shadow: inset 0 2px 0 var(--red); }
.da-tab .tl { display: inline-flex; align-items: center; gap: 7px; height: 100%; padding: 0 4px 0 12px; border: 0; background: none; color: inherit; font: 13px var(--font-sans); white-space: nowrap; }
.da-tab .tl:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.da-tab .dot { color: var(--amber); font-size: 10px; }
.da-tab .x { width: 20px; height: 20px; border: 0; border-radius: 4px; background: none; color: var(--faint); display: inline-flex; align-items: center; justify-content: center; }
.da-tab .x:hover { background: var(--surface2); color: var(--text); }
.da-panel { flex: 1; min-height: 0; display: flex; flex-direction: column; }
.da-st { grid-column: 1 / 4; display: flex; align-items: center; gap: 12px; padding: 0 10px; border-top: 1px solid var(--border); background: var(--surface); font-size: 12px; color: var(--muted); white-space: nowrap; overflow: hidden; }
.da-st .it { display: inline-flex; align-items: center; gap: 6px; }
.da-st .it.bad { color: var(--red); }
.da-keys { border-collapse: collapse; width: 100%; font-size: 13px; }
.da-keys td { padding: 5px 8px; border-bottom: 1px solid var(--border); }
.da-keys td:first-child { width: 170px; white-space: nowrap; }
.da-toast-wrap { position: fixed; right: 16px; bottom: 36px; z-index: 60; }
.da-toast { display: flex; align-items: center; gap: 10px; max-width: 520px; padding: 8px 8px 8px 12px; border-radius: 8px; border: 1px solid var(--border-strong); background: var(--surface2); box-shadow: var(--shadow-md); user-select: text; }
@media (max-width: 900px) {
  .da { grid-template-columns: 44px 220px minmax(0, 1fr); }
  .da-cc span:not(.kd-sp), .da-cc kbd { display: none; }
  .da-cc { width: 32px; padding: 0 8px; }
}
</style>
