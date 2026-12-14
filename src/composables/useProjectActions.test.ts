import { createApp } from 'vue'
import { beforeEach, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { openUrl } from '@tauri-apps/plugin-opener'
import { useProjectActions } from './useProjectActions'
import { useToast } from './useToast'

const runtime = vi.hoisted(() => ({ stateOf: vi.fn(), start: vi.fn() }))
vi.mock('./useProjectRuntime', () => ({ useProjectRuntime: () => runtime }))
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: vi.fn() }))

const project = { id: 'shop', name: 'acme-shop', path: '/home/dev/acme-shop', command: 'npm run dev', port: 8031 }
const actions = createApp({}).runWithContext(useProjectActions)

beforeEach(() => {
  vi.resetAllMocks()
  runtime.stateOf.mockReturnValue('running')
  useToast().toasts.value = []
})

it('hasil start terpisah dari penyimpanan, error dibersihkan pada percobaan berikutnya', async () => {
  runtime.start.mockRejectedValueOnce('port busy')
  expect(await actions.start(project)).toBe(false)
  expect(actions.errors.value.shop).toBe('port busy')
  expect(actions.busy.value.shop).toBe(false)
  expect(await actions.start(project)).toBe(true)
  expect(actions.errors.value.shop).toBe('')
})

it('tidak membuka browser atau memulai ulang server yang tidak menjawab', async () => {
  runtime.stateOf.mockReturnValue('unresponsive')
  await actions.open(project)
  expect(openUrl).not.toHaveBeenCalled()
  expect(runtime.start).not.toHaveBeenCalled()
  expect(useToast().toasts.value[0]?.text).toContain('localhost:8031')
})

it('status running tetap memerlukan jawaban port saat Open', async () => {
  vi.mocked(invoke).mockResolvedValueOnce(false).mockResolvedValueOnce(true)
  await actions.open(project)
  expect(invoke).toHaveBeenCalledWith('site_port_ready', { port: 8031 })
  expect(openUrl).not.toHaveBeenCalled()
  await actions.open(project)
  expect(openUrl).toHaveBeenCalledExactlyOnceWith('http://localhost:8031')
})

it('membatalkan pembukaan bila server berhenti selama pemeriksaan port', async () => {
  vi.mocked(invoke).mockImplementationOnce(async () => {
    runtime.stateOf.mockReturnValue('exited')
    return true
  })
  await actions.open(project)
  expect(openUrl).not.toHaveBeenCalled()
})
