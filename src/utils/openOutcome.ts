// UX-08 / UX-11: hasil Open yang gagal, sama untuk Projects dan tray.
// Kontrak sama dengan `OpenOutcome` dan `ServiceFailure` di
// `src-tauri/src/sites/open.rs` dan `open_services.rs`.

export interface OpenServiceFailure {
  serviceId: string
  serviceName: string
  /** Port di PC yang bentrok; null bila gagal karena hal lain. */
  port: number | null
  /** Port bebas terdekat saat Open gagal. */
  suggestion: number | null
  cause: string
}

export type OpenStage = 'services' | 'server' | 'browser'

export interface OpenOutcome {
  projectId: string
  stage: OpenStage
  cause: string
  service: OpenServiceFailure | null
  /** Hanya di UI: port service sudah diganti pengguna, tinggal Retry. */
  fixed?: boolean
}

export type StepStatus = 'done' | 'failed' | 'skipped' | 'not-opened'

export interface OutcomeStep {
  label: string
  status: StepStatus
  /** Teks status yang dibaca pengguna. */
  text: string
}

const TEXT: Record<StepStatus, string> = { done: 'Done', failed: 'Failed', skipped: 'Skipped', 'not-opened': 'Not opened' }

/**
 * Tahap Open setelah gagal: service (bila ada), dev server, browser. `services`
 * = nama service profil yang ikut dinyalakan; kosong = tahap service tidak
 * ditampilkan kecuali service itu sendiri yang gagal.
 */
export function outcomeSteps(o: OpenOutcome, services: string[], container = false): OutcomeStep[] {
  const steps: OutcomeStep[] = []
  const step = (label: string, status: StepStatus) => steps.push({ label, status, text: TEXT[status] })
  if (o.stage === 'services' && o.service) {
    step(o.service.port ? `${o.service.serviceName} · ${o.service.port}` : o.service.serviceName, o.fixed ? 'done' : 'failed')
  } else if (services.length) {
    step(services.join(', '), 'done')
  }
  const server = container ? 'Container' : 'Development server'
  step(server, o.stage === 'services' ? 'skipped' : o.stage === 'server' ? 'failed' : 'done')
  step('Browser', 'not-opened')
  return steps
}

/** Aksi utama: ganti port service bila ada port bebas, selain itu Retry. */
export function outcomeFix(o: OpenOutcome): { kind: 'service-port'; serviceId: string; port: number } | { kind: 'retry' } {
  const s = o.service
  if (o.stage === 'services' && !o.fixed && s?.port && s.suggestion) return { kind: 'service-port', serviceId: s.serviceId, port: s.suggestion }
  return { kind: 'retry' }
}
