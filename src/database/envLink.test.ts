import { expect, it } from 'vitest'
import { lineRange, mappedKeys, previewValue, selectedLines } from './envLink'

const lines = ['DB_HOST', '', 'DB_PASSWORD', 'REDIS_HOST'].map((key, i) => ({
  key, line: i + 1, secret: i === 2, comment: !key, usedBy: i ? null : 'main', value: '••••••••',
}))

it('blok terbalik tetap memilih key terpakai dan melewati komentar', () => {
  expect(selectedLines(lines, lineRange(3, 1))).toEqual([lines[0], lines[2]])
  expect(lineRange(2, 2)).toEqual([2, 2])
})

it('hanya memetakan nama key di dalam blok dan menyembunyikan nilai rahasia', () => {
  const selected = selectedLines(lines, [1, 3])
  expect(mappedKeys({ host: 'DB_HOST', user: null, port: '', password: 'DB_PASSWORD', database: 'REDIS_HOST' }, selected))
    .toEqual({ host: 'DB_HOST', password: 'DB_PASSWORD' })
  expect(previewValue('DB_PASSWORD', selected)).toBe('hidden')
  expect(previewValue('REDIS_HOST', selected)).toBe('')
})
