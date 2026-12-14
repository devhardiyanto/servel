import { expect, it } from 'vitest'
import { outcomeFix, outcomeSteps, type OpenOutcome } from './openOutcome'

const conflict: OpenOutcome = {
  projectId: 'shop',
  stage: 'services',
  cause: 'MySQL could not start. Port 3306 is in use.',
  service: { serviceId: 'mysql', serviceName: 'MySQL', port: 3306, suggestion: 3307, cause: 'MySQL could not start. Port 3306 is in use.' },
}

it('service gagal: dev server dilewati, browser tidak dibuka, tawarkan port bebas', () => {
  expect(outcomeSteps(conflict, ['MySQL']).map((s) => [s.label, s.text])).toEqual([
    ['MySQL · 3306', 'Failed'],
    ['Development server', 'Skipped'],
    ['Browser', 'Not opened'],
  ])
  expect(outcomeFix(conflict)).toEqual({ kind: 'service-port', serviceId: 'mysql', port: 3307 })
})

it('setelah port diganti hanya Retry yang ditawarkan', () => {
  const fixed = { ...conflict, fixed: true, service: { ...conflict.service!, port: 3307, suggestion: null } }
  expect(outcomeSteps(fixed, ['MySQL'])[0].status).toBe('done')
  expect(outcomeFix(fixed)).toEqual({ kind: 'retry' })
})

it('server gagal: service selesai, server gagal; tanpa service tahapnya tidak ditampilkan', () => {
  const server: OpenOutcome = { projectId: 'shop', stage: 'server', cause: 'exited', service: null }
  expect(outcomeSteps(server, ['MySQL', 'Redis']).map((s) => s.status)).toEqual(['done', 'failed', 'not-opened'])
  expect(outcomeSteps(server, []).map((s) => s.label)).toEqual(['Development server', 'Browser'])
  expect(outcomeSteps({ ...server, stage: 'browser' }, [], true).map((s) => s.status)).toEqual(['done', 'not-opened'])
  expect(outcomeFix(server)).toEqual({ kind: 'retry' })
})
