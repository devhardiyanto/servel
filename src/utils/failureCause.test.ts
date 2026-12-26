import { expect, it } from 'vitest'
import { failureCause } from './failureCause'
import type { ServiceDef } from '@/types/service'

const svc = (id: string, host: string) => ({ id, name: id, ports: [{ host, container: host }] }) as unknown as ServiceDef
const job = (exception: string | null) => ({ id: '1', connection: 'redis', queue: 'default', job: 'App\\Jobs\\Send', failedAt: '', exception })

it('port di exception dicocokkan dengan service Kova', () => {
  const services = [svc('mailpit', '1025'), svc('redis', '6379')]
  const mail = 'Connection could not be established with host "127.0.0.1:1025": stream_socket_client(): refused'
  expect(failureCause([job(mail), job(mail), job('Undefined variable $x')], services)).toMatchObject({ port: '1025', count: 2, service: { id: 'mailpit' } })
  expect(failureCause([job('Connection refused [tcp://127.0.0.1:6379]')], services)?.service.id).toBe('redis')
  expect(failureCause([job('Connection refused [tcp://127.0.0.1:9999]'), job(null)], services)).toBeNull()
  expect(failureCause([job('Invoice 127.0.0.1:1025 is invalid')], services)).toBeNull()
})
