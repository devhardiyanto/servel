import { describe, expect, it } from 'vitest'
import type { Column, SchemaColumn } from './api'
import { exportedColumns, insertProblems, nameList, pagingRisk } from './exportColumns'
import { formatPage, toJson, uniqueNames } from './exportText'

const names = ['id', 'number', 'customer_id', 'status']
const col = (name: string, over: Partial<Column> = {}) => ({ name, type: 'int', nullable: true, primaryKey: false, autoIncrement: false, default: null, editable: true, ...over }) as Column

describe('kolom yang diekspor', () => {
  it('Visible melewatkan kolom tersembunyi, All mengikutkannya', () => {
    expect(exportedColumns(names, ['customer_id'], 'visible', new Set())).toEqual([0, 1, 3])
    expect(exportedColumns(names, ['customer_id'], 'all', new Set())).toEqual([0, 1, 2, 3])
  })
  it('Custom mengikuti urutan grid, bukan urutan mencentang, dan boleh kosong', () => {
    expect(exportedColumns(names, [], 'custom', new Set([3, 0]))).toEqual([0, 3])
    expect(exportedColumns(names, [], 'custom', new Set())).toEqual([])
  })
  it('clipboard hanya memuat kolom terpilih, juga bila namanya kembar', () => {
    const at = exportedColumns(['id', 'id', 'secret'], [], 'custom', new Set([1]))
    const rows = [[1, 2, 'x']].map((r) => at.map((i) => r[i]))
    expect(formatPage('csv', 't', at.map((i) => col(['id', 'id', 'secret'][i])), rows, 'sqlite')).toBe('id\r\n2')
  })
})

describe('nama kembar', () => {
  it('memakai akhiran yang belum dipakai kolom lain', () => {
    expect(uniqueNames(['id', 'id', 'id_2', 'id'])).toEqual(['id', 'id_3', 'id_2', 'id_4'])
    expect(uniqueNames(['id', 'name'])).toEqual(['id', 'name'])
  })
  it('JSON memuat semua kolom sesuai urutan, termasuk nama berupa angka', () => {
    const text = toJson([col('z'), col('id'), col('id'), col('2024')], [[1, 2, 3, null]])
    expect(JSON.parse(text)).toEqual([{ z: 1, id: 2, id_2: 3, 2024: null }])
    expect([...text.matchAll(/"([^"]+)":/g)].map((m) => m[1])).toEqual(['z', 'id', 'id_2', '2024'])
    expect(toJson([col('a')], [])).toBe('[]')
  })
})

describe('peringatan', () => {
  const s = (name: string, over: Partial<SchemaColumn> = {}) => ({ name, nullable: false, default: null, autoIncrement: false, generated: false, ...over }) as SchemaColumn
  it('INSERT: hanya kolom wajib tanpa default yang dianggap kurang', () => {
    const cols = [s('id', { autoIncrement: true }), s('number'), s('note', { nullable: true }), s('status', { default: "'open'" }), s('total', { generated: true })]
    expect(insertProblems(cols, [])).toEqual({ missing: ['number'], generated: [] })
    expect(insertProblems(cols, ['number', 'total'])).toEqual({ missing: [], generated: ['total'] })
  })
  it('risiko baris berulang mengikuti primary key dan jumlah baris', () => {
    const keyed = [col('id', { primaryKey: true })]
    expect(pagingRisk(keyed, 2000)).toBeNull()
    expect(pagingRisk(keyed, 2001)).toBe('changes')
    expect(pagingRisk([col('n')], 20_000)).toBeNull()
    expect(pagingRisk([col('n')], null)).toBe('unkeyed')
  })
  it('daftar nama dipotong', () => {
    expect([nameList(['a']), nameList(['a', 'b']), nameList(['a', 'b', 'c', 'd'])]).toEqual(['a', 'a and b', 'a, b, c and 1 more'])
  })
})
