import { beforeEach, expect, it } from 'vitest'
import { limitFrom, limitText } from './restartLimit'
import { useRestartLimits } from '@/composables/useRestartLimits'

const gaveUp = { kind: 'project' as const, id: 'shop', name: 'acme-shop', attempt: 0, max: 3, gaveUp: true, attempts: 3, lastError: 'the process exited with code 1' }
const store = useRestartLimits()
beforeEach(() => (store.limits.value = {}))

it('kartu hanya muncul saat batas tercapai, dengan jumlah percobaan aktual', () => {
  expect(limitFrom({ ...gaveUp, gaveUp: false })).toBeNull()
  const l = limitFrom(gaveUp)!
  expect(limitText(l)).toBe('3 attempts failed. Last error: the process exited with code 1.')
  expect(limitText({ ...l, attempts: 1, cause: null })).toContain('did not receive a reason')
})

it('dua target disimpan terpisah; restart yang berjalan lagi menghapus kartunya', () => {
  store.receive(gaveUp)
  store.receive({ ...gaveUp, kind: 'service', id: 'redis', name: 'Redis', lastError: 'the container stopped' })
  expect(Object.keys(store.limits.value).sort()).toEqual(['project:shop', 'service:redis'])
  store.receive({ ...gaveUp, gaveUp: false, attempt: 1 })
  expect(Object.keys(store.limits.value)).toEqual(['service:redis'])
})

it('Start again: klik ganda diabaikan, gagal memperbarui penyebab, berhasil menghapus kartu', async () => {
  store.receive(gaveUp)
  let calls = 0
  let finish: (v: string | null) => void = () => {}
  const first = store.startAgain('project', 'shop', () => { calls++; return new Promise((r) => (finish = r)) })
  await store.startAgain('project', 'shop', async () => { calls++; return null })
  expect(calls).toBe(1)
  finish('port 8000 is used by another program')
  await first
  expect(store.limits.value['project:shop'].cause).toContain('port 8000')
  expect(store.limits.value['project:shop'].busy).toBe(false)
  await store.startAgain('project', 'shop', async () => null)
  expect(store.limits.value['project:shop']).toBeUndefined()
})
