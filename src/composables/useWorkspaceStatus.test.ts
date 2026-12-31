import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { useWorkspaceStatus } from './useWorkspaceStatus'

vi.stubGlobal('document', { hidden: false })
vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => undefined })
const replies: ((v: unknown) => void)[] = []
vi.mock('@tauri-apps/api/core', () => ({ Channel: class {}, invoke: () => new Promise((ok) => replies.push(ok)) }))
beforeEach(() => { vi.useFakeTimers(); replies.length = 0 })
afterEach(() => { vi.useRealTimers() })
const flush = () => vi.advanceTimersByTimeAsync(0)
const make = () => useWorkspaceStatus(() => ['/a'], () => ['a'])

it('CR-148-06: dua permintaan bersamaan menyisakan satu hasil dan satu jadwal', async () => {
  const s = make()
  void s.refresh(); void s.refresh()
  replies[1]({ open: true }); await flush()
  replies[0]({ open: false }); await flush()
  expect(s.status.value).toEqual({ open: true })
  expect(vi.getTimerCount()).toBe(1)
})
it('CR-148-10: refresh sesudah panel ditutup tidak meminta atau menjadwalkan apa pun', async () => {
  const s = make()
  void s.refresh()
  s.dispose()
  void s.refresh()
  replies[0]({ open: true }); await flush()
  expect(replies).toHaveLength(1)
  expect(s.status.value).toBeNull()
  expect(vi.getTimerCount()).toBe(0)
})
