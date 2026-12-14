import { afterEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { groupActionLabel } from '@/utils/groupActionLabel'
import { useServices } from './useServices'
import { useLogFocus } from './useLogFocus'
import { useLogFilters } from './useLogFilters'
import type { ServiceDef } from '@/types/service'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('./useTauri', () => ({ useTauri: () => ({ call: invoke }) }))
vi.mock('./useProjectRuntime', () => ({ useProjectRuntime: () => ({}) }))
vi.mock('./useProjectActions', () => ({ useProjectActions: () => ({}) }))
vi.mock('./useConfig', () => ({ useConfig: () => ({ config: ref({ projects: [] }) }) }))
vi.mock('./useToast', () => ({ useToast: () => ({}) }))
vi.mock('./useLogs', () => ({ useLogs: () => ({ lines: ref([]), push: vi.fn() }) }))

afterEach(() => {
  vi.resetAllMocks()
  useServices().uiState.value = {}
  useServices().definitions.value = []
})

describe('Ganti port', () => {
  it('gagal stop tidak memulai ulang service dan bisa dicoba lagi', async () => {
    const services = useServices()
    services.uiState.value.redis = { id: 'redis', status: 'running', selected: true, memMb: null }
    vi.mocked(invoke).mockRejectedValueOnce('failed to stop')
    expect(await services.restart('redis')).toEqual({ kind: 'failed', error: 'failed to stop' })
    expect(invoke).toHaveBeenCalledTimes(1)
    expect(services.uiState.value.redis.status).toBe('running')
    expect((await services.restart('redis')).kind).toBe('started')
    expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).toEqual([
      'services_stop', 'services_stop', 'check_port_conflicts', 'services_start',
    ])
  })

  it('meneruskan konflik, gagal start dan keberhasilan tanpa pilihan profil', async () => {
    const services = useServices()
    services.uiState.value.redis = { id: 'redis', status: 'stopped', selected: false, memMb: null }
    vi.mocked(invoke).mockResolvedValueOnce([{ serviceId: 'redis', port: 6379 }])
    expect((await services.restart('redis')).kind).toBe('port-conflict')
    vi.mocked(invoke).mockResolvedValueOnce([]).mockRejectedValueOnce('start failed')
    expect(await services.restart('redis')).toEqual({ kind: 'failed', error: 'start failed' })
    expect((await services.restart('redis')).kind).toBe('started')
  })
})

it('cakupan kelompok menghitung target tersembunyi saja', () => {
  const a = { id: 'shop-web' }
  const b = { id: 'analytics' }
  expect(groupActionLabel('Start', [a, b], [a])).toBe('Start all 2 in group (1 hidden)')
  expect(groupActionLabel('Stop', [b], [a])).toBe('Stop all 1 in group (1 hidden)')
  expect(groupActionLabel('Start', [b], null)).toBe('Start all')
})

it('fokus service membuka tab kosong dan membersihkan filter lama', async () => {
  const scope = effectScope()
  const services = useServices()
  services.definitions.value = [{ id: 'redis', name: 'Redis' } as ServiceDef]
  const logs = scope.run(() => useLogFilters())!
  logs.textFilter.value = 'old'
  logs.problemsOnly.value = true
  useLogFocus().focusService('redis')
  await nextTick()
  expect(logs.activeTab.value).toBe('svc:redis')
  expect(logs.sourceTabs.value.find((t) => t.value === 'svc:redis')?.match('REDIS')).toBe(true)
  expect(logs.textFilter.value).toBe('')
  expect(logs.problemsOnly.value).toBe(false)
  scope.stop()
})
