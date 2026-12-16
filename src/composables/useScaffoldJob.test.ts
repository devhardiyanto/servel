import { beforeEach, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { jobStatus, useScaffoldJob } from './useScaffoldJob'

const addProject = vi.hoisted(() => vi.fn())
vi.mock('@/composables/useConfig', () => ({ useConfig: () => ({ addProject }) }))
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }))

type Handler = (e: { payload: Record<string, unknown> }) => void
const handlers: Record<string, Handler> = {}
const unlisten = vi.fn()
const created = { path: '/home/dev/acme-shop', suggestion: { name: 'acme-shop', port: 8000, detection: { label: 'Laravel', command: 'php artisan serve' } }, notes: [] }
const job = useScaffoldJob()
const notify = vi.fn()
job.onNotify(notify)

function deferred() {
  let resolve: (v: unknown) => void = () => {}
  let reject: (e: unknown) => void = () => {}
  const promise = new Promise((res, rej) => ((resolve = res), (reject = rej)))
  return { promise, resolve, reject }
}

beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(listen).mockImplementation(async (name, h) => ((handlers[name] = h as unknown as Handler), unlisten))
  addProject.mockImplementation(async () => ({ id: 'p1', name: 'acme-shop' }))
  job.dismiss()
  job.hidden.value = false
})

it('Hide tidak menghentikan job; selesai menambah satu project dan memberi tahu', async () => {
  const run = deferred()
  vi.mocked(invoke).mockReturnValueOnce(run.promise as never)
  const pending = job.run('acme-shop', { template: 'laravel' })
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledTimes(1))
  job.hidden.value = true
  handlers['scaffold://step']({ payload: { job: job.id.value, index: 2, total: 5, label: 'npm install' } })
  handlers['scaffold://output']({ payload: { job: 'old-job', line: 'stale', kind: 'out' } })
  expect(jobStatus(job.phase.value, job.step.value)).toBe('Step 3 of 5 · npm install')
  expect(job.output.value).toEqual([])
  await job.run('acme-shop', {})
  expect(invoke).toHaveBeenCalledTimes(1)
  run.resolve(created)
  await pending
  expect(addProject).toHaveBeenCalledTimes(1)
  expect(job.phase.value).toBe('done')
  expect(notify).toHaveBeenCalledWith('acme-shop is ready in Projects', false)
  expect(unlisten).toHaveBeenCalledTimes(2)
})

it('Cancel saat tersembunyi: tidak ada project, folder dipertahankan, tidak dimulai ulang', async () => {
  const run = deferred()
  vi.mocked(invoke).mockReturnValueOnce(run.promise as never).mockResolvedValueOnce(undefined)
  const pending = job.run('acme-shop', {})
  job.hidden.value = true
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledTimes(1))
  await job.cancel()
  expect(invoke).toHaveBeenLastCalledWith('scaffold_cancel', { job: job.id.value })
  run.reject('Cancelled. The folder was kept.')
  await pending
  expect(job.phase.value).toBe('cancelled')
  expect(addProject).not.toHaveBeenCalled()
  expect(notify).toHaveBeenCalledWith('acme-shop was cancelled', true)
  expect(invoke).toHaveBeenCalledTimes(2)
})

it('gagal: pesan dari perintah, tanpa project', async () => {
  vi.mocked(invoke).mockRejectedValueOnce('`npm install` failed: the registry did not respond')
  await job.run('acme-shop', {})
  expect(job.phase.value).toBe('failed')
  expect(job.failure.value).toContain('registry')
  expect(addProject).not.toHaveBeenCalled()
  expect(jobStatus('failed', null)).toBe('Creation failed')
})

it('CR-02: Cancel selama listener dipasang tidak menjalankan scaffold_run', async () => {
  const gate = deferred()
  vi.mocked(listen).mockImplementation(async (name, h) => { await gate.promise; handlers[name] = h as unknown as Handler; return unlisten })
  vi.mocked(invoke).mockResolvedValue(undefined)
  const pending = job.run('acme-shop', {})
  await job.cancel()
  gate.resolve(undefined)
  await pending
  expect(vi.mocked(invoke).mock.calls.map((c) => c[0])).toEqual(['scaffold_cancel'])
  expect(job.phase.value).toBe('cancelled')
  expect(job.failure.value).toBe('Nothing was created.')
  expect(unlisten).toHaveBeenCalledTimes(2)
})

it('CR-05: listener yang sudah terpasang dilepas bila listener berikutnya gagal', async () => {
  const off = vi.fn()
  vi.mocked(listen).mockResolvedValueOnce(off).mockRejectedValueOnce(new Error('listen failed'))
  await job.run('acme-shop', {})
  expect(off).toHaveBeenCalledTimes(1)
  expect(job.phase.value).toBe('failed')
  expect(invoke).not.toHaveBeenCalled()
})

it('CR-07: Cancel yang gagal terkirim tidak tertahan dan tidak dilaporkan sebagai cancelled', async () => {
  const run = deferred()
  vi.mocked(invoke).mockImplementation(async (cmd) => {
    if (cmd === 'scaffold_cancel') throw new Error('ipc down')
    return run.promise as never
  })
  const pending = job.run('acme-shop', {})
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('scaffold_run', expect.anything()))
  await job.cancel()
  expect(job.cancelling.value).toBe(false)
  expect(job.cancelled.value).toBe(false)
  expect(job.cancelError.value).toContain('ipc down')
  run.reject('`npm install` failed')
  await pending
  expect(job.phase.value).toBe('failed')
})
