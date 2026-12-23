// Ulangi job GitHub Actions yang tidak pernah mendapat mesin.
// Dipakai .github/workflows/retry-unstarted.yml: node scripts/retry-unstarted.mjs <run id>
import { execFileSync } from 'node:child_process'
import { setTimeout as sleep } from 'node:timers/promises'
import { pathToFileURL } from 'node:url'

/** Jeda sebelum percobaan ke-2, ke-3, dan seterusnya, dalam menit. */
export const delays = [5, 10, 20, 30, 45]

const passed = new Set(['success', 'skipped', 'neutral'])

/**
 * `retry`: semua kegagalan karena tidak ada mesin. `failed`: ada job yang
 * sempat berjalan lalu gagal, jadi perlu dilihat orang. `ok`: tidak ada kegagalan.
 */
export function decide(jobs) {
  const bad = jobs.filter((job) => job.conclusion && !passed.has(job.conclusion))
  if (!bad.length) return 'ok'
  return bad.every((job) => !job.runner_name && !job.steps?.length) ? 'retry' : 'failed'
}

/**
 * Mengulang build PR untuk commit lama akan membatalkan build commit terbaru
 * (concurrency di build.yml), jadi hanya commit terakhir PR terbuka yang diulang.
 */
export function current(run, pulls) {
  return run.event !== 'pull_request' || pulls.some((pull) => pull.state === 'open' && pull.head.sha === run.head_sha)
}

export async function supervise(id, { api, wait, log }) {
  for (;;) {
    let run = await api(`actions/runs/${id}`)
    while (run.status !== 'completed') {
      await wait(1)
      run = await api(`actions/runs/${id}`)
    }
    const { jobs } = await api(`actions/runs/${id}/jobs?filter=latest&per_page=100`)
    const verdict = decide(jobs)
    if (verdict !== 'retry') {
      log(verdict === 'ok' ? `Run ${id} passed.` : `Run ${id} has a job that ran and failed, so it is not retried.`)
      return verdict
    }
    const delay = delays[run.run_attempt - 1]
    if (delay === undefined) {
      log(`::error::Still no runner after ${run.run_attempt} attempts. Open run ${id} later and choose Re-run failed jobs.`)
      return 'gave-up'
    }
    log(`Attempt ${run.run_attempt} got no runner. Trying again in ${delay} minutes.`)
    await wait(delay)
    // Selama menunggu, orang bisa sudah mengulangnya atau mendorong commit baru.
    const now = await api(`actions/runs/${id}`)
    if (now.status !== 'completed' || now.run_attempt !== run.run_attempt) continue
    const pulls = now.event === 'pull_request' ? await api(`commits/${now.head_sha}/pulls`) : []
    if (!current(now, pulls)) {
      log(`Run ${id} is for an older commit, so it is not retried.`)
      return 'outdated'
    }
    await api(`actions/runs/${id}/rerun-failed-jobs`, 'POST')
    await wait(1)
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const id = process.argv[2]
  if (!/^\d+$/.test(id ?? '')) throw new Error('Usage: node scripts/retry-unstarted.mjs <run id>')
  const api = (path, method = 'GET') => {
    const out = execFileSync('gh', ['api', '-X', method, `repos/${process.env.GITHUB_REPOSITORY}/${path}`], { encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 })
    return out.trim() ? JSON.parse(out) : null
  }
  const verdict = await supervise(id, { api, wait: (minutes) => sleep(minutes * 60_000), log: console.log })
  if (verdict === 'gave-up') process.exitCode = 1
}
