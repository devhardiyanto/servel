import { describe, expect, it } from 'vitest'
import { editLines, guessSource, isPicked, lineRange, mappedKeys, pickBounds, previewValue, remoteMapping, selectedLines, selectionCount, togglePick } from './envLink'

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

describe('Ctrl+Click picks', () => {
  it('starts from the current block and toggles single lines', () => {
    const picks = togglePick([], [3, 4], 7)
    expect(picks).toEqual([3, 4, 7])
    expect(togglePick(picks, [3, 4], 4)).toEqual([3, 7])
    expect(togglePick([], [0, 0], 5)).toEqual([5])
  })
  it('reports bounds, membership and a label', () => {
    expect(pickBounds([2, 9], [3, 7])).toEqual([3, 7])
    expect(pickBounds([2, 9], [])).toEqual([2, 9])
    expect(isPicked(5, [3, 7], [3, 7])).toBe(false)
    expect(isPicked(5, [3, 7], [])).toBe(true)
  })
})

it('menyebut key yang dipakai menebak tipe', () => {
  const row = (key: string, value: string, secret = false) => ({ key, value, secret, line: 1, comment: false, usedBy: null })
  expect(guessSource('mysql', [row('DB_LOG_CONNECTION', 'mysql'), row('DB_LOG_HOST', '127.0.0.1')], {})).toBe('DB_LOG_CONNECTION=mysql')
  expect(guessSource('mariadb', [row('DB_CONNECTION', 'mysql')], {})).toBe('DB_CONNECTION=mysql')
  expect(guessSource('postgres', [row('DB_CONNECTION', 'mysql')], {})).toBe('')
  expect(guessSource('postgres', [row('DATABASE_URL', '••••', true)], { url: 'DATABASE_URL' })).toBe('DATABASE_URL')
  expect(guessSource('redis', [row('REDIS_HOST', 'cache')], {})).toBe('REDIS_HOST')
})

it('menulis pilihan seperti di desain', () => {
  expect(selectionCount([13, 18], [], 6)).toBe('6 lines, 13 to 18')
  expect(selectionCount([4, 4], [], 1)).toBe('Line 4')
  expect(selectionCount([1, 9], [2, 7], 2)).toBe('2 lines: 2, 7')
})
