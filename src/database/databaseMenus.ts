// Susunan menu bar, pintasan yang bisa diubah, dan ikon tab Kova Database.
import type { MenuDef } from '@/editor/menus'
import type { Shortcut } from './databaseShortcuts'

export const menuShortcuts: Record<string, Shortcut> = {
  'File: New query': 'newQuery', 'View: Search Objects…': 'search',
  'Query: Run': 'run', 'Query: Format SQL': 'format', 'Query: Run selection': 'selection', 'Query: Explain': 'explain',
}

export const MENUS: MenuDef[] = [
  { id: 'file', label: 'File', mnemonic: 'f', items: ['File: New query', 'File: Open SQL file…', 'File: Save SQL file', 'File: Database settings', 'File: New Connection…', 'File: Add connection from env…', 'File: Import Connections…', '-', 'File: Export Table…', '-', 'File: Close Tab', '-', 'File: Show Kova Main Window'] },
  { id: 'edit', label: 'Edit', mnemonic: 'e', items: ['Edit: Save Changes', 'Edit: Discard Changes', '-', 'Edit: Add Row', 'Edit: Delete Selected Rows'] },
  { id: 'view', label: 'View', mnemonic: 'v', items: ['View: Search Objects…', 'View: Search Tab', 'View: Connections', 'View: Filter Sidebar', '-', 'View: Refresh'] },
  { id: 'query', label: 'Query', mnemonic: 'q', items: ['Query: Run', 'Query: Run selection', 'Query: Run all', '-', 'Query: Format SQL', 'Query: Explain', 'Query: Preview changes'] },
  { id: 'tools', label: 'Tools', mnemonic: 't', items: ['Tools: Find data…', 'Tools: Run SQL file…', 'Tools: Schema diff', 'Tools: Data compare', 'Tools: Data transfer', 'Tools: Database export', '-', 'Tools: Flush database…'] },
  { id: 'help', label: 'Help', mnemonic: 'h', items: ['Help: Keyboard Shortcuts', 'Help: Show Kova Main Window'] },
]

const TAB_ICONS: Record<string, string> = {
  table: 'table', search: 'search', findData: 'search', object: 'db', mongo: 'collection', diagram: 'schema', schemaDiff: 'diff', dataCompare: 'diff',
  transfer: 'swap', tabularImport: 'import', databaseDump: 'export', settings: 'settings', query: 'code', structure: 'key',
}
export function tabIcon(kind: string): string {
  return TAB_ICONS[kind] ?? 'db'
}
