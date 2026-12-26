import type { FailedJob } from '@/utils/laravelTools'
import type { ServiceDef } from '@/types/service'

export interface FailureCause { service: ServiceDef; port: string; count: number }

/**
 * Job yang gagal karena tidak bisa menghubungi service Kova: port di pesan
 * exception dicocokkan dengan service. Null bila tidak ada pola yang jelas.
 */
export function failureCause(jobs: FailedJob[], services: ServiceDef[]): FailureCause | null {
  const counts = new Map<string, number>()
  for (const j of jobs) {
    if (!/refused|could not be established|unable to connect|timed out/i.test(j.exception ?? '')) continue
    const port = /(?:127\.0\.0\.1|localhost)["']?(?::|;?\s*port\s*[=:]?\s*)(\d{2,5})/i.exec(j.exception ?? '')?.[1]
    if (port) counts.set(port, (counts.get(port) ?? 0) + 1)
  }
  let best: FailureCause | null = null
  for (const [port, count] of counts) {
    const service = services.find((d) => d.ports.some((p) => p.host === port))
    if (service && count > (best?.count ?? 0)) best = { service, port, count }
  }
  return best
}
