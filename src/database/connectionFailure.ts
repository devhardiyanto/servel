// Koneksi project yang gagal dibuka: service Kova yang mati, atau host di luar PC ini.
import type { ServiceDef } from '@/types/service'
import type { Connection } from './api'

const LOCAL = new Set(['127.0.0.1', 'localhost', '::1', '0.0.0.0'])

/** Service Kova yang memegang port koneksi ini, atau null. */
export function kovaServiceFor(conn: Pick<Connection, 'host' | 'port'> | null | undefined, services: ServiceDef[]): ServiceDef | null {
  if (!conn?.port || !LOCAL.has(conn.host.toLowerCase())) return null
  return services.find((d) => d.ports.some((p) => Number(p.host) === conn.port)) ?? null
}
