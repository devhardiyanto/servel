// Keadaan gagal (KD-X2): judul, penjelasan, dan aksi utama per jenis DbError.
import type { DbError, DbErrorKind, TestResult, TestStep } from './api'

export type ErrorAction = 'editConnection' | 'retry' | 'tunnelSettings' | 'unlock' | 'none'

export interface ErrorView { title: string; hint: string; primary: ErrorAction; primaryLabel: string }

export function errorView(e: DbError, subject: string): ErrorView {
  switch (e.kind) {
    case 'auth':
      return { title: `Could not log in to ${subject}`, hint: 'The server rejected the user or password. Check them in the connection settings.', primary: 'editConnection', primaryLabel: 'Edit connection' }
    case 'network':
      return { title: `Could not reach ${subject}`, hint: 'The host did not answer. Check that the server is running and the host and port are right.', primary: 'retry', primaryLabel: 'Retry' }
    case 'timeout':
      return { title: `${subject} did not answer in time`, hint: 'The server or the network is slow, or a firewall drops the connection.', primary: 'retry', primaryLabel: 'Retry' }
    case 'tls':
      return { title: `Secure connection to ${subject} failed`, hint: 'The server and the SSL setting of this connection do not match.', primary: 'editConnection', primaryLabel: 'Edit connection' }
    case 'tunnel':
      return { title: `SSH tunnel for ${subject} failed`, hint: 'Kova could not open the SSH tunnel. Check the SSH host, user and key.', primary: 'tunnelSettings', primaryLabel: 'Open tunnel settings' }
    case 'keyring':
      return { title: 'Kova could not read the saved password', hint: 'The password is kept in the system keyring (Windows Credential Manager, macOS Keychain or Secret Service), and the keyring refused or is locked. Unlock it, or enter the password again in the connection settings.', primary: 'editConnection', primaryLabel: 'Enter password again' }
    case 'locked':
      return { title: `Writes are locked on ${subject}`, hint: 'This is a production connection. Unlock writes for a few minutes to change data.', primary: 'unlock', primaryLabel: 'Unlock writes' }
    case 'notFound':
      return { title: `${subject} was not found`, hint: 'It may have been renamed or removed. Refresh to load the current list.', primary: 'retry', primaryLabel: 'Refresh' }
    case 'sql':
      return { title: 'The database returned an error', hint: 'Nothing was changed.', primary: 'none', primaryLabel: '' }
    case 'unsupported':
      return { title: 'Not available yet', hint: 'This action is not supported for this connection in this version of Kova Database.', primary: 'none', primaryLabel: '' }
    default:
      return { title: `Something went wrong with ${subject}`, hint: 'Copy the details if you want to report it.', primary: 'retry', primaryLabel: 'Retry' }
  }
}

/**
 * Baris galat di editor. MySQL menulis `at line N` dihitung dari awal
 * statement; mesin lain tidak menyebut baris, jadi awal statement yang dipakai.
 */
export function errorLine(message: string, start: number): number {
  const m = /\bat line (\d+)\b/i.exec(message)
  return m ? start + Math.max(1, Number(m[1])) - 1 : start
}

/** Teks untuk Copy details. */
export function errorDetails(e: DbError, context: string): string {
  const lines = [`${context}`, `Kind: ${e.kind}`, `Message: ${e.message}`]
  if (e.step) lines.push(`Step: ${e.step}`)
  if (e.detail) lines.push(`Detail: ${e.detail}`)
  return lines.join('\n')
}

export const STEP_ORDER: TestStep['step'][] = ['tunnel', 'dns', 'connect', 'auth', 'query']

export interface StepRow { step: TestStep['step']; label: string; state: 'ok' | 'err' | 'no'; note: string }

export interface StepLabels { tunnel: string; connect: string; auth: string; query: string }

/**
 * Baris langkah tes (KD-C4, X2): yang lulus, yang gagal, dan yang tidak
 * dicoba. Langkah tunnel hanya muncul bila koneksi memakai SSH.
 */
export function stepRows(result: TestResult, labels: StepLabels, withTunnel: boolean): StepRow[] {
  const names = { dns: 'Resolve host name (DNS)', ...labels }
  const done = new Map(result.steps.map((s) => [s.step, s]))
  const failed = result.error?.step ?? result.steps.find((s) => !s.ok)?.step ?? null
  const rows: StepRow[] = []
  let stop = false
  for (const step of STEP_ORDER) {
    if (step === 'tunnel' && !withTunnel && !done.has('tunnel')) continue
    if (step === 'dns' && !done.has('dns') && failed !== 'dns') continue
    const s = done.get(step)
    if (stop) { rows.push({ step, label: names[step], state: 'no', note: 'not tried' }); continue }
    if (s?.ok) rows.push({ step, label: names[step], state: 'ok', note: `${s.ms} ms` })
    else if (s || failed === step) {
      rows.push({ step, label: names[step], state: 'err', note: result.error?.message ?? 'failed' })
      stop = true
    } else if (!result.ok) {
      rows.push({ step, label: names[step], state: 'no', note: 'not tried' })
      stop = true
    }
  }
  return rows
}

export function isConnectionError(kind: DbErrorKind): boolean {
  return kind === 'auth' || kind === 'network' || kind === 'timeout' || kind === 'tls' || kind === 'tunnel' || kind === 'keyring'
}
