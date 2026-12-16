<script setup lang="ts">
// Pohon koneksi dengan role tree: panah pindah/buka/lipat, Shift F10 membuka menu.
import { nextTick, ref } from 'vue'
import { emit as emitEvent } from '@tauri-apps/api/event'
import ContextMenu, { type MenuItem } from '@/editor/ContextMenu.vue'
import Icon from './Icon.vue'
import { isSystemDatabase, selectTableSql, systemPath } from '../mysqlTree'
import {
  asDbError, dbDdl, dbDrop, dbTruncate, type Connection, type NodeKind, type TreeNode,
} from '../api'
import { colorCss, connectionUrl, isBrowsable, isRemote, kindLabel } from '../connections'
import {
  closeTab, confirm, connect, copyText, db, disconnect, editConnection, live, loadChildren, loadConnections, nodeId, openConnectionTab,
  duplicate, remove, openTab, openFindData, openDatabaseTool, openDiagram, openMongoCollection, openRedisDatabase, openObjectTab, openQueryTab, openStructure, openTable, refreshConnection, requestUnlock, selectConnection, tableRefFrom, tableTabId, tabCommands, toast, withWriteLock, writesLocked,
} from '../store'
import { showMain } from '@/editor/api'
import { useConnectionRows, type Row } from './useConnectionRows'
import { formatDetail } from '../treeFormat'

const emit = defineEmits<{ newConnection: []; importConnections: [] }>()
const {
  mode, filter, rows, items, focusId,
} = useConnectionRows()
function addLink(projectId?: string) { db.dialog = { kind: 'env', projectId } }
function projectMenu(event: MouseEvent | KeyboardEvent, projectId?: string) {
  if (!projectId) return
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
  menu.value = { x: event instanceof MouseEvent ? event.clientX : rect.left, y: event instanceof MouseEvent ? event.clientY : rect.bottom,
    label: 'Project', items: [{ label: 'Add connection from env…', run: () => addLink(projectId) }] }
}
const listEl = ref<HTMLElement | null>(null)
const filterEl = ref<HTMLInputElement | null>(null)
const menu = ref<{ x: number; y: number; items: MenuItem[]; label: string } | null>(null)

const ICON: Record<NodeKind, string> = {
  database: 'db', schema: 'schema', group: 'folder', table: 'table', collection: 'table', view: 'view', routine: 'func', trigger: 'trigger', column: 'column', index: 'index',
}

function focusRow(id: string): void {
  db.selected = id
  void nextTick(() => listEl.value?.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`)?.focus())
}

async function toggle(r: Extract<Row, { type: 'conn' | 'node' }>, open?: boolean): Promise<void> {
  const next = open ?? !r.expanded
  db.expanded[r.id] = next
  if (!next) return
  if (r.type === 'conn') {
    if (live(r.conn.id).status !== 'connected') await connect(r.conn.id)
  } else if (r.node.hasChildren) await loadChildren(r.conn.id, r.node.path)
}

/** Klik atau Enter. */
async function activate(r: Extract<Row, { type: 'conn' | 'node' }>, how: 'click' | 'enter' | 'dbl'): Promise<void> {
  db.selected = r.id
  if (r.type === 'conn') {
    // SQL: langsung ke daftar tabel (OT-02); Redis dan MongoDB membuka tab koneksi.
    if (isBrowsable(r.conn.kind)) {
      if (!r.expanded || live(r.conn.id).status !== 'connected') await selectConnection(r.conn.id)
      return
    }
    openConnectionTab(r.conn.id)
    if (how !== 'click' || !r.expanded) await toggle(r, true)
    else if (live(r.conn.id).status === 'error') await connect(r.conn.id)
    return
  }
  const n = r.node
  if (n.kind === 'collection') {
    if (how !== 'click') openMongoCollection(r.conn.id, n.path)
    return
  }
  if (n.kind === 'table' || n.kind === 'view') {
    openTable(r.conn.id, tableRefFrom(n), undefined, how === 'click')
    return
  }
  if (n.kind === 'database' && r.conn.kind === 'redis') {
    openRedisDatabase(r.conn.id, n.path[0])
    return
  }
  if (n.kind === 'database' || n.kind === 'schema') {
    if (r.conn.kind !== 'mongodb') openObjectTab(r.conn.id, n.path, n.name)
    if (!r.expanded) await toggle(r, true)
    const tables = db.nodes[r.id]?.items?.find((c) => c.kind === 'group' && /^tables?$/i.test(c.name))
    if (tables) { db.expanded[nodeId(r.conn.id, tables.path)] = true; void loadChildren(r.conn.id, tables.path) }
    return
  }
  if (n.hasChildren) await toggle(r)
}

function parentOf(r: Extract<Row, { type: 'conn' | 'node' }>): string | null {
  if (r.type === 'conn') return null
  const parentPath = r.level === 3 && isSystemDatabase(r.node) ? [systemPath] : r.node.path.slice(0, -1)
  return nodeId(r.conn.id, parentPath)
}

function onKey(e: KeyboardEvent, r: Extract<Row, { type: 'conn' | 'node' }>): void {
  const list = items.value
  const i = list.findIndex((x) => x.id === r.id)
  const expandable = r.type === 'conn' || r.node.hasChildren
  let handled = true
  if (e.key === 'ArrowDown') { const n = list[i + 1]; if (n) focusRow(n.id) }
  else if (e.key === 'ArrowUp') { const n = list[i - 1]; if (n) focusRow(n.id) }
  else if (e.key === 'Home') { if (list[0]) focusRow(list[0].id) }
  else if (e.key === 'End') { const n = list[list.length - 1]; if (n) focusRow(n.id) }
  else if (e.key === 'ArrowRight') {
    if (expandable && !r.expanded) void toggle(r, true)
    else if (r.expanded) { const n = list[i + 1]; if (n && n.level > r.level) focusRow(n.id) }
  } else if (e.key === 'ArrowLeft') {
    if (r.expanded) void toggle(r, false)
    else {
      const p = parentOf(r)
      const target = p && list.find((x) => x.id === p) ? p : r.type === 'node' ? nodeId(r.conn.id, []) : null
      if (target) focusRow(target)
    }
  } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'd' && r.type === 'node' && r.node.kind === 'table') {
    openStructure(r.conn.id, tableRefFrom(r.node))
  } else if (e.key === 'Enter') void activate(r, 'enter')
  else if (e.key === ' ') { if (expandable) void toggle(r) }
  else if (e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey)) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect()
    openMenu(r, box.left + 24, box.bottom)
  } else handled = false
  if (handled) { e.preventDefault(); e.stopPropagation() }
}

// --- menu klik kanan ---------------------------------------------------------

function onContext(e: MouseEvent, r: Extract<Row, { type: 'conn' | 'node' }>): void {
  e.preventDefault()
  db.selected = r.id
  openMenu(r, e.clientX, e.clientY)
}

function openMenu(r: Extract<Row, { type: 'conn' | 'node' }>, x: number, y: number): void {
  if (r.type === 'conn') menu.value = { x, y, items: connMenu(r.conn), label: r.conn.name }
  else if (r.node.kind === 'table' || r.node.kind === 'view') menu.value = { x, y, items: tableMenu(r.conn, r.node), label: r.node.name }
  else if (r.node.kind === 'collection') menu.value = { x, y, label: r.node.name, items: [
    { label: 'Open collection', run: () => openMongoCollection(r.conn.id, r.node.path) },
  ] }
  else if (r.node.kind === 'database' && r.conn.kind === 'redis') menu.value = { x, y, label: r.node.name, items: [
    { label: 'Open database', run: () => openRedisDatabase(r.conn.id, r.node.path[0]) },
    { label: 'Refresh', keys: 'F5', run: () => loadChildren(r.conn.id, [], true) },
  ] }
  else if (r.node.kind === 'database') {
    const items: MenuItem[] = [
      { label: 'Find data…', keys: 'Ctrl Shift F', run: () => openFindData(r.conn.id, r.node.path[0]) },
    ]
    if (r.conn.kind !== 'mongodb') items.push(
      { label: 'ER diagram', run: () => openDiagram(r.conn.id, r.node.path[0]) },
      { label: 'Database export…', run: () => openDatabaseTool('databaseDump', { connectionId: r.conn.id, database: r.node.path[0] }) },
    )
    items.push({ label: 'Refresh', keys: 'F5', run: () => loadChildren(r.conn.id, r.node.path, true) })
    menu.value = { x, y, label: r.node.name, items }
  }
  else if (r.node.hasChildren) menu.value = { x, y, label: r.node.name, items: [{ label: 'Refresh', keys: 'F5', run: () => loadChildren(r.conn.id, r.node.path, true) }] }
}

function closeMenu(): void {
  menu.value = null
  if (db.selected) focusRow(db.selected)
}

function connMenu(c: Connection): MenuItem[] {
  const on = live(c.id).status === 'connected'
  const items: MenuItem[] = [
    on
      ? { label: 'Refresh', keys: 'F5', run: () => { if (c.kind === 'redis') tabCommands.get(`c:${c.id}`)?.refresh?.(); void refreshConnection(c.id) } }
      : { label: 'Connect', run: () => void selectConnection(c.id) },
    { label: 'Disconnect', disabled: !on, run: () => disconnect(c.id) },
    { label: '', sep: true },
    { label: 'Edit connection…', run: () => editConnection(c.id) },
    { label: c.link ? 'Copy values to a saved connection' : 'Duplicate', run: () => duplicate(c) },
    { label: 'Copy as URL', run: () => copyText(connectionUrl(c), 'Connection URL copied. It does not include the password.') },
  ]
  if (c.source === 'linked' && c.projectId) items.push({ label: 'Open project in Kova', run: () => openProject(c) })
  if (isBrowsable(c.kind)) items.push({ label: 'Connection details', run: () => openConnectionTab(c.id) })
  if (c.kind === 'redis' && c.link) items.push({ label: 'Connection details', run: () => openTab({ id: 'details:' + c.id, title: c.name, kind: 'connection', connId: c.id }) })
  items.push({ label: '', sep: true }, { label: 'Remove connection…', run: () => remove(c) })
  return items
}

async function openProject(c: Connection): Promise<void> {
  try {
    await emitEvent('kova-editor-show', { screen: 'projects', projectId: c.projectId })
    await showMain()
  } catch (e) {
    toast(asDbError(e).message)
  }
}

function tableMenu(c: Connection, n: TreeNode): MenuItem[] {
  const ref = tableRefFrom(n)
  const what = n.kind === 'view' ? 'view' : 'table'
  const items: MenuItem[] = [
    { label: 'Open data', keys: 'Enter', run: () => openTable(c.id, ref) },
    { label: `New query on ${n.name}`, run: () => openQueryTab(selectTableSql(ref, c.kind === 'mysql' || c.kind === 'mariadb', c.kind === 'mssql'), c.id, ref.database) },
    { label: '', sep: true },
    { label: 'Export…', run: () => { openTable(c.id, ref); db.tabs.find((t) => t.id === tableTabId(c.id, ref))!.openExport = true } },
    { label: 'Copy name', run: () => copyText(n.name, `Copied ${n.name}.`) },
    { label: 'Copy CREATE statement', run: () => copyDdl(c, n) },
    { label: '', sep: true },
  ]
  if (n.kind === 'table') {
    items.splice(1, 0, { label: 'Structure', keys: 'Ctrl D', run: () => openStructure(c.id, ref) },
      { label: 'ER diagram', run: () => openDiagram(c.id, ref.database, ref) },
      { label: 'Import CSV / Excel…', run: () => openDatabaseTool('tabularImport', { connectionId: c.id, database: ref.database }, null, ref) },
      { label: 'Compare data…', run: () => openDatabaseTool('dataCompare', { connectionId: c.id, database: ref.database }, null, ref) })
    items.push({ label: 'Truncate…', run: () => truncate(c, n) })
  }
  items.push({ label: `Drop ${what}…`, run: () => drop(c, n) })
  return items
}

async function copyDdl(c: Connection, n: TreeNode): Promise<void> {
  try {
    await copyText(await dbDdl(c.id, tableRefFrom(n)), `Copied the CREATE statement of ${n.name}.`)
  } catch (e) {
    toast(`Couldn't read the definition of ${n.name}: ${asDbError(e).message}`)
  }
}

/** Production: buka kunci dulu, lalu konfirmasi dengan mengetik nama. */
async function ensureWritable(c: Connection): Promise<boolean> {
  if (!writesLocked(c.id)) return true
  return requestUnlock(c.id)
}

async function truncate(c: Connection, n: TreeNode): Promise<void> {
  if (!(await ensureWritable(c))) return
  const ok = await confirm({
    title: `Truncate ${n.name}?`,
    body: `Every row in ${n.name} on ${c.name} is deleted. This cannot be undone.`,
    typeText: n.name, action: 'Truncate table', danger: true,
  })
  if (!ok) return
  try {
    const done = await withWriteLock(c.id, () => dbTruncate(c.id, tableRefFrom(n)))
    if (done === null) return
    toast(`Truncated ${n.name}.`)
    tabCommands.get(tableTabId(c.id, tableRefFrom(n)))?.refresh?.()
    void loadChildren(c.id, n.path.slice(0, -1), true)
  } catch (e) {
    toast(`Couldn't truncate ${n.name}: ${asDbError(e).message}`)
  }
}

async function drop(c: Connection, n: TreeNode): Promise<void> {
  if (!(await ensureWritable(c))) return
  const what = n.kind === 'view' ? 'view' : 'table'
  const ok = await confirm({
    title: `Drop ${what} ${n.name}?`,
    body: `The ${what} ${n.name} and all its data are removed from ${c.name}. This cannot be undone.`,
    typeText: n.name, action: `Drop ${what}`, danger: true,
  })
  if (!ok) return
  try {
    const done = await withWriteLock(c.id, () => dbDrop(c.id, tableRefFrom(n)))
    if (done === null) return
    const tab = db.tabs.find((t) => t.id === tableTabId(c.id, tableRefFrom(n)))
    if (tab) { tabCommands.delete(tab.id); await closeTab(tab.id) }
    toast(`Dropped ${n.name}.`)
    void loadChildren(c.id, n.path.slice(0, -1), true)
  } catch (e) {
    toast(`Couldn't drop ${n.name}: ${asDbError(e).message}`)
  }
}

function onTreeFocus(): void {
  // Fokus masuk ke tree (Tab): pastikan ada item terpilih.
  if (!db.selected && focusId.value) db.selected = focusId.value
}

function statusLabel(c: Connection): string {
  const s = live(c.id).status
  return s === 'connected' ? 'connected' : s === 'connecting' ? 'connecting' : s === 'error' ? 'connection failed' : ''
}

defineExpose({
  focusFilter: () => filterEl.value?.focus(),
  focusTree: () => { if (focusId.value) focusRow(focusId.value) },
})
</script>

<template>
  <aside id="da-side" class="kdt" aria-label="Connections">
    <div class="kdt-h">
      <span>Connections</span>
      <select v-model="mode" aria-label="Group connections">
        <option value="project">By project</option><option value="folder">By folder</option><option value="type">By type</option>
      </select>
      <span class="kd-sp"></span>
      <button type="button" class="kd-ib" aria-label="New connection" title="New connection (Ctrl N)" @click="emit('newConnection')"><Icon name="plus" /></button>
      <button type="button" class="kd-ib" aria-label="Import connections" title="Import from DBeaver or Navicat" @click="emit('importConnections')"><Icon name="import" /></button>
    </div>
    <label class="kdt-filter">
      <Icon name="search" />
      <input ref="filterEl" v-model="filter" type="text" spellcheck="false" placeholder="Filter connections and tables" aria-label="Filter connections and tables" @keydown.esc="filter = ''" />
    </label>

    <div v-if="db.loading && !db.connections.length" class="kdt-list" aria-busy="true" aria-label="Loading connections">
      <div v-for="i in 5" :key="i" class="kd-skel" :style="{ paddingLeft: '14px' }">
        <span class="skeleton" style="width: 10px; height: 10px"></span><span class="skeleton" :style="{ width: 80 + (i * 23) % 70 + 'px', height: '10px' }"></span>
      </div>
    </div>
    <div v-else-if="db.loadError" class="kdt-msg" role="alert">
      <p>Couldn't load the connection list.</p>
      <p class="kd-help">{{ db.loadError.message }}</p>
      <button type="button" class="kd-btn sm" @click="loadConnections">Retry</button>
    </div>
    <div v-else-if="!db.connections.length" class="kdt-msg">
      <p>No connections yet.</p>
      <button type="button" class="kdt-add" @click="addLink()">Add connection from env…</button>
      <button type="button" class="kd-btn sm pri" @click="emit('newConnection')">New connection</button>
    </div>
    <div v-else-if="!rows.length" class="kdt-msg">
      <p>Nothing matches "{{ filter }}".</p>
      <p class="kd-help">The filter looks at connection names and tables that are already loaded.</p>
    </div>

    <div v-else ref="listEl" class="kdt-list" role="tree" aria-label="Connections and objects" @focusin="onTreeFocus">
      <template v-for="r in rows" :key="r.key">
        <div v-if="r.type === 'group'" class="kdt-grp" :tabindex="r.projectId ? 0 : undefined" @contextmenu.prevent="projectMenu($event, r.projectId)" @keydown.shift.f10.prevent="projectMenu($event, r.projectId)">{{ r.label }}<span class="kd-help">{{ r.hint }}</span></div>
        <button v-else-if="r.type === 'add'" type="button" class="kdt-add" @click="addLink(r.projectId)"><Icon name="plus" />Add connection from env…</button>

        <div
          v-else-if="r.type === 'conn'" class="kdt-n" role="treeitem" :data-id="r.id" :aria-level="1" :aria-expanded="r.expanded"
          :aria-selected="db.selected === r.id" :tabindex="focusId === r.id ? 0 : -1" :class="{ sel: db.selected === r.id }"
          :style="{ paddingLeft: '8px' }" :title="`${r.conn.name} · ${kindLabel(r.conn.kind)} · ${r.conn.host || r.conn.database}`"
          @click="activate(r, 'click')" @keydown="onKey($event, r)" @contextmenu="onContext($event, r)"
        >
          <span class="tw" :class="{ open: r.expanded }" @click.stop="toggle(r)"><Icon name="chev" /></span>
          <span class="kd-sw" :style="{ background: colorCss(r.conn.color, r.conn.id) }" aria-hidden="true"></span>
          <span class="t">{{ r.conn.name }}</span>
          <span v-if="r.conn.production" class="kd-tag err">production</span>
          <span v-else-if="r.conn.source === 'linked' && isRemote(r.conn)" class="kd-tag warn">remote</span>
          <span v-if="live(r.conn.id).status === 'connecting'" class="kd-spin st" aria-hidden="true"></span>
          <span v-else-if="live(r.conn.id).status === 'connected'" class="on st" aria-hidden="true"></span>
          <span v-else-if="live(r.conn.id).status === 'error'" class="bad st" aria-hidden="true"><Icon name="warn" :size="12" /></span>
          <span v-if="statusLabel(r.conn)" class="sr-only">, {{ statusLabel(r.conn) }}</span>
        </div>

        <div
          v-else-if="r.type === 'node'" class="kdt-n" role="treeitem" :data-id="r.id" :aria-level="r.level"
          :aria-expanded="r.node.hasChildren ? r.expanded : undefined" :aria-selected="db.selected === r.id" :tabindex="focusId === r.id ? 0 : -1"
          :title="r.node.name" :class="{ sel: db.selected === r.id, mu: (r.node.kind === 'group' || r.conn.kind === 'redis') && r.node.detail === '0' }" :style="{ paddingLeft: 8 + (r.level - 1) * 14 + 'px' }"
          @click="activate(r, 'click')" @dblclick="activate(r, 'dbl')" @keydown="onKey($event, r)" @contextmenu="onContext($event, r)"
        >
          <span v-if="r.node.hasChildren" class="tw" :class="{ open: r.expanded }" @click.stop="toggle(r)"><Icon name="chev" /></span>
          <span v-else class="tw"></span>
          <span class="ic"><Icon :name="ICON[r.node.kind]" /></span>
          <span class="t">{{ r.node.name }}</span>
          <span v-if="r.node.detail" class="c">{{ formatDetail(r.node.detail) }}</span>
        </div>

        <div v-else class="kdt-note" :class="r.tone" role="presentation" :style="{ paddingLeft: 8 + (r.level - 1) * 14 + 20 + 'px' }">
          <span v-if="r.tone === 'loading'" class="kd-spin" aria-hidden="true"></span>
          <span class="t">{{ r.text }}</span>
          <button v-if="r.tone === 'err' && r.retryPath" type="button" class="kd-btn sm quiet" @click="loadChildren(r.conn.id, r.retryPath, true)">Retry</button>
          <button v-else-if="r.tone === 'err'" type="button" class="kd-btn sm quiet" @click="openConnectionTab(r.conn.id)">Details</button>
        </div>
      </template>
    </div>

    <ContextMenu v-if="menu" :items="menu.items" :x="menu.x" :y="menu.y" :label="menu.label" @close="closeMenu" />
  </aside>
</template>

<style scoped>
.kdt { grid-row: 2; border-right: 1px solid var(--border); background: var(--surface); display: flex; flex-direction: column; min-height: 0; min-width: 0; overflow: hidden; }
.kdt-add { display: flex; gap: 5px; align-items: center; padding: 6px 14px; color: var(--accent); border: 0; background: transparent; font: inherit; }
.kdt-add:hover { text-decoration: underline; }
.kdt-h select { min-width: 0; font-size: 11px; color: inherit; background: transparent; border: 0; }
.kdt-h { height: 34px; flex: none; display: flex; align-items: center; gap: 4px; padding: 0 6px 0 14px; font-size: 12px; font-weight: 600; color: var(--muted); }
.kdt-filter { display: flex; align-items: center; gap: 6px; margin: 0 10px 6px; height: 28px; padding: 0 8px; border-radius: var(--radius-xs); border: 1px solid var(--border-strong); background: var(--bg); color: var(--muted); flex: none; }
.kdt-filter:focus-within { outline: 2px solid var(--accent); outline-offset: -1px; }
.kdt-filter input { flex: 1; min-width: 0; height: 26px; border: 0; background: none; color: var(--text); font: 12px var(--font-sans); outline: none; }
.kdt-list { flex: 1; min-height: 0; overflow: auto; padding-bottom: 8px; }
.kdt-grp { display: flex; align-items: center; justify-content: space-between; padding: 8px 12px 3px; font-size: 12px; font-weight: 600; color: var(--muted); }
.kdt-n { display: flex; align-items: center; gap: 6px; height: 24px; padding-right: 10px; white-space: nowrap; overflow: hidden; font-size: 13px; cursor: pointer; outline: none; }
.kdt-n:hover { background: color-mix(in srgb, var(--text) 4%, transparent); }
.kdt-n.sel { background: color-mix(in srgb, var(--accent) 12%, transparent); }
.kdt-n:focus-visible { box-shadow: inset 0 0 0 1px var(--accent); }
.kdt-n.mu { color: var(--faint); }
.kdt-n .tw { width: 14px; height: 14px; flex: none; display: inline-flex; color: var(--muted); }
.kdt-n .tw.open :deep(svg) { transform: rotate(90deg); }
.kdt-n .ic { display: inline-flex; color: var(--muted); flex: none; }
.kdt-n .t { overflow: hidden; text-overflow: ellipsis; min-width: 0; }
.kdt-n .c { margin-left: auto; padding-left: 8px; font: 11px var(--font-mono); color: var(--faint); }
.kdt-n .kd-tag { margin-left: 2px; }
.kdt-n .st { margin-left: auto; }
.kdt-n .on { width: 7px; height: 7px; border-radius: 50%; background: var(--green); flex: none; }
.kdt-n .bad { color: var(--red); display: inline-flex; }
.kdt-note { display: flex; align-items: center; gap: 6px; min-height: 24px; padding-right: 8px; font-size: 12px; color: var(--muted); }
.kdt-note .t { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.kdt-note.err { color: var(--red); }
.kdt-msg { padding: 12px 14px; display: flex; flex-direction: column; align-items: flex-start; gap: 8px; font-size: 13px; }
.kdt-msg p { margin: 0; }
</style>
