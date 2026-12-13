import { expect, it } from 'vitest'
import { editLines, lineRange, mappedKeys, previewValue, remoteMapping, selectedLines } from './envLink'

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

it('pemetaan ulang host mengaktifkan production untuk server jauh dan URL tersamarkan', () => {
  const hosts = [
    { ...lines[0], key: 'DB_HOST_APP', value: 'db.example.test' },
    { ...lines[0], key: 'LOCAL_HOST', value: '127.0.0.1' },
    { ...lines[0], key: 'LOCAL_URL', value: 'postgres://localhost:5432/analytics' },
    { ...lines[2], key: 'DB_URL_APP' },
  ]
  expect(remoteMapping({ host: 'DB_HOST_APP' }, hosts)).toBe(true)
  expect(remoteMapping({ host: 'LOCAL_HOST' }, hosts)).toBe(false)
  expect(remoteMapping({ url: 'LOCAL_URL' }, hosts)).toBe(false)
  expect(remoteMapping({ url: 'DB_URL_APP' }, hosts)).toBe(true)
})

it('edit tetap menemukan key yang bergeser keluar dari blok lama', () => {
  expect(editLines(lines, [1, 2], { host: 'REDIS_HOST', password: 'DB_PASSWORD' }))
    .toEqual([lines[0], lines[2], lines[3]])
})
