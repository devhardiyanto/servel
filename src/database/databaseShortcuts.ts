export const shortcuts = {
  run: { label: 'Run statement', key: 'Ctrl+Enter' },
  selection: { label: 'Run selection', key: 'Ctrl+Shift+Enter' },
  format: { label: 'Format SQL', key: 'Alt+Shift+F' },
  explain: { label: 'Explain', key: 'Ctrl+E' },
  newQuery: { label: 'New query tab', key: 'Ctrl+T' },
  search: { label: 'Search everything', key: 'Ctrl+P' },
  results: { label: 'Toggle results', key: 'Ctrl+J' },
} as const
export type Shortcut = keyof typeof shortcuts
export const shortcutIds = Object.keys(shortcuts) as Shortcut[]
const reserved = new Set(['Ctrl+N', 'Ctrl+O', 'Ctrl+S', 'Ctrl+W', 'F5', 'Ctrl+R', 'F10', 'Alt+F4', 'Shift+F10',
  'Ctrl+A', 'Ctrl+C', 'Ctrl+V', 'Ctrl+X', 'Ctrl+Z', 'Ctrl+Y', 'Ctrl+Shift+Z', 'Ctrl+Space'])

export const shortcutKey = (id: Shortcut, bindings: Record<string,string>) => bindings[id] || shortcuts[id].key

export function shortcutError(id: Shortcut, key: string, bindings: Record<string,string>): string {
  if (reserved.has(key)) return 'This shortcut is reserved.'
  if (!/^(?:(?:Ctrl|Alt)\+.+|F(?:[1-9]|1[0-2]))$/.test(key) || /\+(Ctrl|Control|Alt|Shift|Meta)$/.test(key) ||
      /^Alt\+[FEVTQH]$/.test(key)) return 'Use a key with Ctrl or Alt, or a function key.'
  const conflict = shortcutIds.find((other) => other !== id && shortcutKey(other, bindings) === key)
  return conflict ? `Already assigned to ${shortcuts[conflict].label}.` : ''
}

/** Pintasan tetap (tidak bisa diubah) untuk daftar Keyboard shortcuts. */
export const FIXED_SHORTCUTS: [string, string][] = [
  ['Ctrl Shift F', 'Find data'], ['Ctrl F', 'Search table rows'], ['F3 / Shift F3', 'Next / previous match'],
  ['Ctrl O', 'Open SQL file'], ['Ctrl N', 'New connection'], ['F5', 'Refresh the tab or the connection'],
  ['Ctrl S', 'Save the SQL file or preview grid edits'], ['Ctrl W', 'Close tab'], ['Esc', 'Close a dialog or panel'],
  ['Enter, F2', 'Edit the cell'], ['Space', 'Open the cell panel'], ['Delete', 'Mark selected rows for delete'],
  ['Shift click header', 'Sort by more columns'], ['Shift F10', 'Context menu in the sidebar and grid header'], ['Alt, F10', 'Menu bar'],
]
