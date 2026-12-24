import { expect, it } from 'vitest'
import { draft, moveRow, positions } from './schemaDraft'

it('writes a position only for new columns before the end', () => {
  const rows = [draft({ name: 'id' }, true), draft({ name: 'due_at' }, true), draft({ name: 'created_at' }, true)]
  const added = draft({ name: 'paid_at' })
  rows.push(added)
  expect(positions(rows)).toEqual({})
  moveRow(rows, added, -1)
  expect(positions(rows)).toEqual({ paid_at: 'due_at' })
  rows[1].deleted = true
  expect(positions(rows)).toEqual({ paid_at: 'id' })
  moveRow(rows, added, -1)
  moveRow(rows, added, -1)
  expect(rows.indexOf(added)).toBe(1)
})
