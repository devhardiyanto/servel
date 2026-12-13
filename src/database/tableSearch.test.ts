import { describe, expect, it } from 'vitest'
import { gridSearchTerm, matchParts, findMatches, markedCells, nextMatch, replacements, searchType } from './tableSearch'

const cells = [
  { row: 0, col: 1, name: 'name', text: 'A+B a+b', editable: true },
  { row: 1, col: 1, name: 'name', text: 'a+b', editable: false },
]
describe('pencarian di halaman grid', () => {
  it('menyorot teks literal, mendukung kapitalisasi dan beberapa hasil per sel', () => {
    expect(findMatches(cells, '', true)).toEqual([])
    expect(findMatches(cells, 'a+b', true)).toHaveLength(2)
    const matches = findMatches(cells, 'a+b', false)
    expect(matches.map(m => m.start)).toEqual([0, 4, 0])
    const parts = markedCells(matches, 1).get('0:1')!
    expect(parts.map(p => p.text).join('')).toBe(cells[0].text)
    expect(parts.filter(p => p.current).map(p => p.text)).toEqual(['a+b'])
  })
  it('melompat dari akhir ke awal dan sebaliknya', () => {
    expect(nextMatch(2, 3)).toBe(0)
    expect(nextMatch(0, 3, true)).toBe(2)
    expect(nextMatch(0, 0)).toBe(-1)
  })
  it('menyiapkan satu perubahan per sel, melewati kolom baca saja', () => {
    expect(replacements(findMatches(cells, 'a+b', false), '$&abc').map(m => m.text)).toEqual(['$&abc $&abc'])
  })
  it('membedakan kolom teks, angka, tanggal dan biner', () => {
    expect(['varchar(10)', 'bigint', 'timestamp with time zone', 'bytea', 'geometry'].map(searchType))
      .toEqual(['text', 'number', 'date', 'skip', 'skip'])
  })
})

it('Find data mempertahankan teks literal dan menyorot tanpa menafsirkan regex', () => {
  expect(gridSearchTerm('INV-0042')).toBe('INV-0042')
  expect(gridSearchTerm('NULL')).toBe('"NULL"')
  expect(gridSearchTerm('^a, "b"')).toBe('"^a, \\"b\\""')
  expect(matchParts('xA+b a+bz', 'a+b')).toEqual(['x', 'A+b', ' ', 'a+b', 'z'])
  expect(matchParts('<tag>', '')).toEqual(['<tag>'])
})
