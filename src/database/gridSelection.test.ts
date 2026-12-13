import { describe, expect, it } from 'vitest'
import { selectGridRow } from './gridSelection'

const plain = { shiftKey: false, ctrlKey: false, metaKey: false }
const shift = { ...plain, shiftKey: true }
const initial = selectGridRow({ anchor: null, rows: [] }, 3, plain)

describe('Pilihan baris grid', () => {
  it('Shift berulang memperpanjang, memperpendek, dan membalik rentang dari baris awal', () => {
    let selection = initial
    for (const [row, expected] of [
      [4, [3, 4]], [5, [3, 4, 5]], [4, [3, 4]], [3, [3]], [1, [1, 2, 3]], [4, [3, 4]],
    ] as const) {
      selection = selectGridRow(selection, row, shift)
      expect(selection).toEqual({ anchor: 3, rows: expected })
    }
  })

  it.each(['ctrlKey', 'metaKey'])('%s menambah dan melepas baris tanpa membuang pilihan lain', (modifier) => {
    const toggle = { ...plain, [modifier]: true }
    const added = selectGridRow(initial, 7, toggle)
    expect(added.rows).toEqual([3, 7])
    expect(selectGridRow(added, 3, toggle).rows).toEqual([7])
    expect(selectGridRow(added, 5, shift).rows).toEqual([5, 6, 7])
    expect(selectGridRow(added, 1, plain)).toEqual({ anchor: 1, rows: [1] })
  })

  it('Shift pertama tanpa titik awal memilih satu baris', () => {
    expect(selectGridRow({ anchor: null, rows: [] }, 0, shift)).toEqual({ anchor: 0, rows: [0] })
  })
})
