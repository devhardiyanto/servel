// Isi menu bar Kova Editor (KE1 K1). Setiap item menunjuk perintah palet
// lewat labelnya, jadi menu dan palet selalu menjalankan hal yang sama.
// Perintah yang tidak ada (mis. fitur yang belum digabung) dilewati.
// Tanpa import supaya bisa diuji langsung dengan `node --test`.

export interface ShellCmd { label: string; keys?: string; run: () => void | Promise<void> }
/** Label perintah palet, `-` pemisah, atau Quick Open dengan prefix. */
export type MenuRef = string | { label: string; keys?: string; quick: string }
export interface MenuDef { id: string; label: string; /** Huruf untuk Alt+huruf. */ mnemonic: string; items: MenuRef[] }
export interface MenuEntry { label: string; keys?: string; sep?: boolean; quick?: string; run?: () => void | Promise<void> }

export const MENUS: MenuDef[] = [
  {
    id: 'file', label: 'File', mnemonic: 'f',
    items: [
      'File: New File…', 'File: New Folder…', '-',
      'File: Save', 'File: Save All', 'File: Revert File', '-',
      'File: Reopen with Encoding', 'File: Save with Encoding', '-',
      'Workspaces: Add Folder to Workspace…', 'Workspaces: Open Kova Project Group…', 'Workspaces: Import .code-workspace (Preview)…', '-',
      'Preferences: Editor Settings', '-',
      'View: Close Editor',
    ],
  },
  {
    id: 'edit', label: 'Edit', mnemonic: 'e',
    items: [
      'Edit: Undo', 'Edit: Redo', '-',
      'Edit: Cut', 'Edit: Copy', 'Edit: Paste', '-',
      'Edit: Find', 'Edit: Replace', 'Search: Find in Files', 'Search: Replace in Files', '-',
      'Edit: Toggle Line Comment', 'Format Document', 'Rename Symbol', 'Quick Fix…', '-',
      'Explorer: Undo File Operation',
    ],
  },
  {
    id: 'selection', label: 'Selection', mnemonic: 's',
    items: [
      'Selection: Select All', 'Selection: Expand Selection', 'Selection: Select Line', '-',
      'Selection: Copy Line Up', 'Selection: Copy Line Down', 'Selection: Move Line Up', 'Selection: Move Line Down', '-',
      'Selection: Add Cursor Above', 'Selection: Add Cursor Below', 'Selection: Add Next Occurrence',
    ],
  },
  {
    id: 'view', label: 'View', mnemonic: 'v',
    items: [
      { label: 'Command Palette…', keys: 'Ctrl Shift P', quick: '>' }, '-',
      'Explorer: Focus', 'Search: Find in Files', 'View: Show Outline', '-',
      'View: Toggle Problems', 'View: Show Output', 'View: Toggle Terminal', '-',
      'View: Split Editor', 'View: Move Editor into Other Group', 'View: Close Editor Group', '-',
      'View: Toggle Word Wrap',
    ],
  },
  {
    id: 'go', label: 'Go', mnemonic: 'g',
    items: [
      { label: 'Go to File…', keys: 'Ctrl P', quick: '' },
      'Go to Symbol in Editor…', 'Go to Line…', '-',
      'View: Focus First Editor Group', 'View: Focus Second Editor Group', '-',
      'File: Reveal Active File in Explorer',
    ],
  },
  {
    id: 'terminal', label: 'Terminal', mnemonic: 't',
    items: [
      'Terminal: New Terminal', 'View: Toggle Terminal', '-',
      'Tasks: Run Task…', '-',
      'Kova: Start Dev Server', 'Kova: Restart Dev Server', 'Kova: Stop Dev Server', 'Kova: Open Dev Server in Browser',
    ],
  },
  {
    id: 'help', label: 'Help', mnemonic: 'h',
    items: [
      { label: 'Show All Commands', keys: 'Ctrl Shift P', quick: '>' }, '-',
      'Language Server: Restart', '-',
      'Kova: Show main window', 'Kova: About Kova Editor',
    ],
  },
]

/** Label tanpa kategori: `File: Save` → `Save`. */
export function shortLabel(label: string): string {
  const i = label.indexOf(': ')
  return i > 0 && i < 24 ? label.slice(i + 2) : label
}

/** Item menu yang siap tampil: perintah yang ada saja, tanpa pemisah ganda. */
export function resolveMenu(def: MenuDef, commands: ShellCmd[]): MenuEntry[] {
  const out: MenuEntry[] = []
  for (const ref of def.items) {
    if (ref === '-') {
      if (out.length && !out[out.length - 1].sep) out.push({ label: '', sep: true })
      continue
    }
    if (typeof ref === 'object') {
      out.push({ label: ref.label, keys: ref.keys, quick: ref.quick })
      continue
    }
    const c = commands.find((x) => x.label === ref)
    if (c) out.push({ label: shortLabel(c.label), keys: c.keys, run: c.run })
  }
  while (out.length && out[out.length - 1].sep) out.pop()
  return out
}

/** Menu untuk Alt+huruf, atau null. */
export function menuForKey(key: string, menus: MenuDef[] = MENUS): MenuDef | null {
  const k = key.toLowerCase()
  return menus.find((m) => m.mnemonic === k) ?? null
}
