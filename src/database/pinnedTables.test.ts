import { expect, it, vi } from 'vitest'
vi.stubGlobal('localStorage', { getItem: () => '["b"', setItem: vi.fn() })
import { isPinned, pinnedFirst, togglePin } from './pinnedTables'
import type { TreeNode } from './api'

it('keeps pinned tables first in their original order', () => {
  const items = ['a', 'b', 'c', 'd'].map((name) => ({ name }) as TreeNode)
  expect(pinnedFirst(items, (n) => n.name, () => false)).toBe(items)
  togglePin('d'); togglePin('b')
  expect(pinnedFirst(items, (n) => n.name).map((n) => n.name)).toEqual(['b', 'd', 'a', 'c'])
  togglePin('b')
  expect(isPinned('b')).toBe(false)
})
