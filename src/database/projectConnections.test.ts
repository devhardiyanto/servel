import { expect, it } from 'vitest'
import { inputFrom } from './connections'
import type { Connection } from './api'

const base = {
  id: 'c1', name: 'acme-shop', kind: 'mysql', host: '127.0.0.1', port: 3306, user: 'root', database: 'acme_shop', hasPassword: true,
  production: false, color: null, group: null, tunnel: null, tls: 'prefer', link: null, projectId: 'p1', projectName: 'acme-shop',
  envFile: null, serverVersion: null, lastUsed: null,
} as const

it('koneksi manual membawa project saat diedit; koneksi dari env tidak', () => {
  expect(inputFrom({ ...base, source: 'saved' } as Connection).projectId).toBe('p1')
  expect(inputFrom({ ...base, source: 'linked' } as Connection).projectId).toBeNull()
})
