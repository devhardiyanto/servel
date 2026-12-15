import { expect, it } from 'vitest'
import { applyToMatches, columnMatches, columnStorageKey } from './columnFilter'

const all = ['id', 'product_variant_id', 'created_at', 'updated_at', 'deleted_at', 'product_name']

it('cocok tanpa beda huruf, koma = salah satu', () => {
  expect(columnMatches('Product_Name', 'name')).toBe(true)
  expect(all.filter((c) => columnMatches(c, '_at, name'))).toEqual(['created_at', 'updated_at', 'deleted_at', 'product_name'])
  expect(columnMatches('id', '  ')).toBe(true)
})

it('sembunyikan dan tampilkan yang cocok; satu kolom selalu tampil', () => {
  const hidden = applyToMatches(all, [], '_at', false)
  expect(hidden).toEqual(['created_at', 'updated_at', 'deleted_at'])
  expect(applyToMatches(all, hidden, 'updated', true)).toEqual(['created_at', 'deleted_at'])
  const none = applyToMatches(all, [], '', false)
  expect(none.length).toBe(all.length - 1)
  expect(applyToMatches(all, ['gone'], 'x', true)).toEqual([])
})

it('kunci penyimpanan per tabel', () => {
  expect(columnStorageKey('c1', { database: 'shop', schema: 'public', name: 'orders' })).toBe('kova.db.columns:c1:shop.public.orders')
})
