// Tabel yang disematkan di atas daftar (KD-O2, Pin to top), diingat per komputer.
import { reactive } from 'vue'
import type { TreeNode } from './api'

const KEY = 'kova.db.pins'
function load(): string[] {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(KEY) ?? '[]')
    return Array.isArray(value) ? value.filter((x): x is string => typeof x === 'string') : []
  } catch { return [] }
}
const pins = reactive(new Set(load()))

export const isPinned = (id: string) => pins.has(id)

export function togglePin(id: string): void {
  if (!pins.delete(id)) pins.add(id)
  localStorage.setItem(KEY, JSON.stringify([...pins]))
}

/** Yang disematkan dulu, urutan lain tetap. */
export function pinnedFirst(items: TreeNode[], id: (node: TreeNode) => string, pinned = isPinned): TreeNode[] {
  const top = items.filter((node) => pinned(id(node)))
  return top.length ? [...top, ...items.filter((node) => !pinned(id(node)))] : items
}
