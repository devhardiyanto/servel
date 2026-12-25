// Menu klik kanan koneksi (KD-C6) dan tabel (KD-O2) di sidebar. Aksi yang
// butuh dialog milik komponen dikirim lewat `actions`.
import type { MenuItem } from '@/editor/ContextMenu.vue'
import type { Connection, TreeNode } from '../api'
import { connectionUrl, isBrowsable } from '../connections'
import { shortcutKey } from '../databaseShortcuts'
import { selectTableSql } from '../mysqlTree'
import { isPinned, togglePin } from '../pinnedTables'
import { queryPreferences } from '../queryState'
import {
  copyText, db, disconnect, duplicate, editConnection, live, nodeId, openConnectionTab, openDatabaseTool, openDiagram, openQueryTab,
  openStructure, openTab, openTable, refreshConnection, remove, selectConnection, tableRefFrom, tableTabId, tabCommands,
} from '../store'

const keys = (id: 'newQuery') => shortcutKey(id, queryPreferences.value.shortcuts).split('+').join(' ')

export function connectionMenu(c: Connection, openProject: (c: Connection) => void): MenuItem[] {
  const on = live(c.id).status === 'connected'
  const items: MenuItem[] = []
  if (isBrowsable(c.kind)) items.push({ label: 'New query', icon: 'code', keys: keys('newQuery'), run: () => openQueryTab('', c.id, c.database) })
  items.push(
    on
      ? { label: 'Refresh', icon: 'refresh', keys: 'F5', run: () => { if (c.kind === 'redis') tabCommands.get(`c:${c.id}`)?.refresh?.(); void refreshConnection(c.id) } }
      : { label: 'Connect', icon: 'db', run: () => void selectConnection(c.id) },
    { label: 'Disconnect', icon: 'x', disabled: !on, run: () => disconnect(c.id) },
    { label: '', sep: true },
    { label: 'Edit connection…', icon: 'settings', run: () => editConnection(c.id) },
    { label: c.link ? 'Copy values to a saved connection' : 'Duplicate', icon: 'plus', run: () => duplicate(c) },
    { label: 'Copy as URL', icon: 'copy', run: () => copyText(connectionUrl(c), 'Connection URL copied. It does not include the password.') },
  )
  if (c.source === 'linked' && c.projectId) items.push({ label: 'Open project in Kova', icon: 'folder', run: () => openProject(c) })
  if (isBrowsable(c.kind)) items.push({ label: 'Connection details', icon: 'db', run: () => openConnectionTab(c.id) })
  if (c.kind === 'redis' && c.link) items.push({ label: 'Connection details', icon: 'db', run: () => openTab({ id: 'details:' + c.id, title: c.name, kind: 'connection', connId: c.id }) })
  items.push({ label: '', sep: true }, { label: 'Remove connection…', icon: 'trash', danger: true, run: () => remove(c) })
  return items
}

export interface TableActions {
  truncate: (c: Connection, n: TreeNode) => void
  drop: (c: Connection, n: TreeNode) => void
  copyDdl: (c: Connection, n: TreeNode) => void
}

export function tableMenu(c: Connection, n: TreeNode, actions: TableActions): MenuItem[] {
  const ref = tableRefFrom(n)
  const what = n.kind === 'view' ? 'view' : 'table'
  const table = n.kind === 'table'
  const id = nodeId(c.id, n.path)
  const target = { connectionId: c.id, database: ref.database }
  const items: MenuItem[] = [
    { label: 'Open data', icon: 'table', keys: 'Enter', run: () => openTable(c.id, ref) },
    ...(table ? [{ label: 'Structure', icon: 'key', keys: 'Ctrl D', run: () => openStructure(c.id, ref) }] : []),
    { label: `New query on ${n.name}`, icon: 'code', run: () => openQueryTab(selectTableSql(ref, c.kind === 'mysql' || c.kind === 'mariadb', c.kind === 'mssql'), c.id, ref.database) },
    ...(table ? [{ label: 'ER diagram from here', icon: 'schema', run: () => openDiagram(c.id, ref.database, ref) }] : []),
    { label: '', sep: true },
    { label: 'Export…', icon: 'export', run: () => { openTable(c.id, ref); db.tabs.find((t) => t.id === tableTabId(c.id, ref))!.openExport = true } },
    ...(table ? [
      { label: 'Import CSV or Excel…', icon: 'import', run: () => openDatabaseTool('tabularImport', target, null, ref) },
      { label: 'Compare data…', icon: 'diff', run: () => openDatabaseTool('dataCompare', target, null, ref) },
    ] : []),
    { label: 'Copy name', icon: 'copy', run: () => copyText(n.name, `Copied ${n.name}.`) },
    { label: 'Copy CREATE statement', icon: 'copy', run: () => actions.copyDdl(c, n) },
    { label: isPinned(id) ? 'Unpin' : 'Pin to top', icon: 'pin', run: () => togglePin(id) },
    { label: '', sep: true },
  ]
  if (table) {
    items.push({ label: 'Truncate…', icon: 'trash', danger: true, run: () => actions.truncate(c, n) })
  }
  items.push({ label: `Drop ${what}…`, icon: 'trash', danger: true, run: () => actions.drop(c, n) })
  return items
}
