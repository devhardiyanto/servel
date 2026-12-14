import { createApp } from 'vue'
import { beforeEach, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { openUrl } from '@tauri-apps/plugin-opener'
import { useProjectActions } from './useProjectActions'
import { useToast } from './useToast'

const runtime = vi.hoisted(() => ({ stateOf: vi.fn(), start: vi.fn(), stop: vi.fn() }))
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

it('UX-08: service gagal melewati dev server dan tidak membuka browser', async () => {
  runtime.stateOf.mockReturnValue('stopped')
  const failure = { serviceId: 'mysql', serviceName: 'MySQL', port: 3306, suggestion: 3307, cause: 'MySQL could not start. Port 3306 is in use.' }
  vi.mocked(invoke).mockImplementation(async (cmd) => (cmd === 'site_open_services' ? failure : undefined))
  await actions.open({ ...project, startServices: true, profileId: 'web' })
  expect(invoke).toHaveBeenCalledWith('site_open_services', expect.anything())
  expect(runtime.start).not.toHaveBeenCalled()
  expect(openUrl).not.toHaveBeenCalled()
  const { useOpenOutcome } = await import('./useOpenOutcome')
  expect(useOpenOutcome().outcomes.value.shop).toMatchObject({ stage: 'services', service: failure })
  expect(actions.opening.value.shop).toBeUndefined()
})

it('UX-08: Cancel selama service dinyalakan tidak memulai dev server', async () => {
  runtime.stateOf.mockReturnValue('stopped')
  let release: (v: null) => void = () => {}
  vi.mocked(invoke).mockImplementation((cmd) => (cmd === 'site_open_services' ? new Promise((r) => (release = r as typeof release)) : Promise.resolve(undefined)))
  const p = { ...project, startServices: true, profileId: 'web' }
  const pending = actions.open(p)
  await actions.cancelOpen(p)
  release(null)
  await pending
  expect(runtime.start).not.toHaveBeenCalled()
  expect(openUrl).not.toHaveBeenCalled()
})

it('UX-08: Open kedua selama menunggu tidak memulai ulang', async () => {
  runtime.stateOf.mockReturnValue('stopped')
  let release: (v: null) => void = () => {}
  vi.mocked(invoke).mockImplementation((cmd) => (cmd === 'site_open_services' ? new Promise((r) => (release = r as typeof release)) : Promise.resolve(undefined)))
  const p = { ...project, startServices: true, profileId: 'web' }
  const first = actions.open(p)
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('site_open_services', expect.anything()))
  await actions.open(p)
  expect(vi.mocked(invoke).mock.calls.filter((c) => c[0] === 'site_open_services')).toHaveLength(1)
  await actions.cancelOpen(p)
  release(null)
  await first
})

it('UX-11: Open yang sedang berjalan dari tray tidak dimulai lagi di jendela utama', async () => {
  runtime.stateOf.mockReturnValue('stopped')
  vi.mocked(invoke).mockImplementation(async (cmd) => (cmd === 'site_open_claim' ? false : undefined))
  await actions.open({ ...project, startServices: true, profileId: 'web' })
  expect(invoke).not.toHaveBeenCalledWith('site_open_services', expect.anything())
  expect(runtime.start).not.toHaveBeenCalled()
  expect(actions.opening.value.shop).toBeUndefined()
  expect(useToast().toasts.value[0]?.text).toContain('already opening from the tray')
})

it('UX-11: Cancel dari tray menghentikan penantian di jendela utama', async () => {
  runtime.stateOf.mockReturnValue('stopped')
  let release: (v: null) => void = () => {}
  vi.mocked(invoke).mockImplementation((cmd) => (cmd === 'site_open_services' ? new Promise((r) => (release = r as typeof release)) : Promise.resolve(undefined)))
  const p = { ...project, startServices: true, profileId: 'web' }
  const pending = actions.open(p)
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('site_open_services', expect.anything()))
  actions.syncOpening([])
  release(null)
  await pending
  expect(runtime.start).not.toHaveBeenCalled()
  expect(invoke).toHaveBeenCalledWith('site_open_release', { id: 'shop' })
})
