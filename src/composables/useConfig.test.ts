import { expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { useConfig } from './useConfig'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

it('CR-01: addProject yang gagal tidak menghapus project lain yang tersimpan sesudahnya', async () => {
  const cfg = useConfig()
  let failFirst: (e: unknown) => void = () => {}
  let writes = 0
  vi.mocked(invoke).mockImplementation(async (cmd) => {
    if (cmd === 'config_read') return { version: 7, projects: [], profiles: [], groups: [] } as never
    if (cmd === 'config_write' && ++writes === 1) return new Promise((_, rej) => (failFirst = rej)) as never
    return undefined as never
  })
  await cfg.load()
  const a = cfg.addProject('/home/dev/acme-api').catch(() => 'failed')
  const b = cfg.addProject('/home/dev/acme-shop')
  await vi.waitFor(() => expect(writes).toBe(1))
  failFirst(new Error('disk full'))
  expect(await a).toBe('failed')
  await b
  const writesMade = vi.mocked(invoke).mock.calls.filter((c) => c[0] === 'config_write')
  const last = writesMade[writesMade.length - 1][1] as { config: { projects: { name: string }[] } }
  expect(cfg.config.value.projects.map((p) => p.name)).toEqual(['acme-shop'])
  expect(last.config.projects.map((p) => p.name)).toEqual(['acme-shop'])
})
