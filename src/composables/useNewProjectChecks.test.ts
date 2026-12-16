import { ref } from 'vue'
import { beforeEach, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { useNewProjectChecks } from './useNewProjectChecks'
import type { TemplateId } from '@/utils/newProject'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

function deferred<T>() {
  let resolve: (v: T) => void = () => {}
  let reject: (e: unknown) => void = () => {}
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)))
  return { promise, resolve, reject }
}

function setup() {
  const input = { template: ref<TemplateId>('laravel'), name: ref(''), parent: ref('/home/dev/code'), version: ref(''), fallbackTool: () => 'php' }
  return { input, checks: useNewProjectChecks(input, 0) }
}

const tick = () => new Promise((r) => setTimeout(r, 0))

beforeEach(() => vi.resetAllMocks())

it('CR-04: jawaban scaffold_check lama yang datang belakangan tidak menimpa yang baru', async () => {
  const { input, checks } = setup()
  const slow = deferred<string>()
  const fast = deferred<string>()
  vi.mocked(invoke).mockReturnValueOnce(slow.promise as never).mockReturnValueOnce(fast.promise as never)
  input.name.value = 'acme'
  checks.scheduleCheck()
  await tick()
  input.name.value = 'acme-shop'
  checks.scheduleCheck()
  await tick()
  fast.resolve('/home/dev/code/acme-shop')
  await tick()
  slow.reject('acme already exists')
  await tick()
  expect(checks.target.value).toBe('/home/dev/code/acme-shop')
  expect(checks.nameError.value).toBe('')
})

it('CR-04: daftar runtime milik template lama diabaikan', async () => {
  const { input, checks } = setup()
  const php = deferred<unknown>()
  const node = deferred<unknown>()
  vi.mocked(invoke).mockReturnValueOnce(php.promise as never).mockReturnValueOnce(node.promise as never)
  const first = checks.loadRuntimes()
  input.template.value = 'vue'
  const second = checks.loadRuntimes()
  node.resolve({ tool: 'node', mise: true, installed: ['22'], uv: false })
  await second
  php.resolve({ tool: 'php', mise: true, installed: ['8.4'], uv: false })
  await first
  expect(checks.runtimes.value?.tool).toBe('node')
})

it('dispose mengabaikan jawaban yang masih di jalan', async () => {
  const { input, checks } = setup()
  const late = deferred<string>()
  vi.mocked(invoke).mockReturnValueOnce(late.promise as never)
  input.name.value = 'acme-shop'
  checks.scheduleCheck()
  await tick()
  checks.dispose()
  late.resolve('/home/dev/code/acme-shop')
  await tick()
  expect(checks.target.value).toBe('')
})
