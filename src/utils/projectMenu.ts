// Isi menu ⋯ project, sama di daftar dan panel detail.
import type { MenuItem } from '@/components/ui/UiMenu.vue'
import type { Project, ProjectGroup } from '@/types/mise'
import { groupIdOf } from '@/utils/projectGroups'

export function projectMenu(p: Project, groups: ProjectGroup[], canShift: (delta: -1 | 1) => boolean): MenuItem[] {
  const hasFolder = !!p.path
  const items: MenuItem[] = [
    { id: 'folder', label: 'Open folder', icon: 'folder', disabled: !hasFolder },
    { id: 'terminal', label: 'Terminal here', icon: 'terminal', disabled: !hasFolder },
    { id: 'vscode', label: 'Open in VS Code', icon: 'code', disabled: !hasFolder },
  ]
  if ((p.port ?? 0) > 0) items.push({ id: 'copy-url', label: 'Copy URL', icon: 'link', hint: `localhost:${p.port}` })
  const current = groupIdOf(p, groups)
  items.push({
    id: 'move',
    label: 'Move to group',
    icon: 'folder-plus',
    separator: true,
    children: [
      ...groups.map((g) => ({ id: `move:${g.id}`, label: g.name, disabled: g.id === current, hint: g.id === current ? 'current' : undefined })),
      { id: 'move:', label: 'Ungrouped', disabled: current === null, hint: current === null ? 'current' : undefined },
      { id: 'move-new', label: 'New group…', separator: true },
    ],
  })
  items.push({ id: 'up', label: 'Move up', icon: 'up', hint: 'Alt+↑', disabled: !canShift(-1) })
  items.push({ id: 'down', label: 'Move down', icon: 'down', hint: 'Alt+↓', disabled: !canShift(1) })
  items.push({ id: 'settings', label: 'Project settings…', icon: 'sliders', separator: true })
  items.push({ id: 'remove', label: 'Remove project…', icon: 'trash', separator: true, danger: true })
  return items
}
