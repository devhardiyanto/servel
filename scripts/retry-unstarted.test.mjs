import assert from 'node:assert/strict'
import test from 'node:test'
import { current, decide, delays, supervise } from './retry-unstarted.mjs'

const unstarted = { conclusion: 'cancelled', runner_name: '', steps: [] }
const copied = { conclusion: 'cancelled', runner_name: null, steps: [] }
const broken = { conclusion: 'failure', runner_name: 'GitHub Actions 7', steps: [{ name: 'Build' }] }
const good = { conclusion: 'success', runner_name: 'GitHub Actions 8', steps: [{}] }
const skipped = { conclusion: 'skipped', runner_name: '', steps: [] }

test('only jobs that never got a runner are retried', () => {
  assert.equal(decide([good, skipped]), 'ok')
  assert.equal(decide([good, unstarted, copied, skipped]), 'retry')
  assert.equal(decide([good, unstarted, broken]), 'failed')
})

test('a pull request run is retried only for its latest commit', () => {
  const run = { event: 'pull_request', head_sha: 'a' }
  assert.ok(current(run, [{ state: 'open', head: { sha: 'a' } }]))
  assert.ok(!current(run, [{ state: 'open', head: { sha: 'b' } }]))
  assert.ok(!current(run, [{ state: 'closed', head: { sha: 'a' } }]))
  assert.ok(current({ event: 'workflow_dispatch', head_sha: 'a' }, []))
})

/** Server tiruan: tiap percobaan memakai daftar job berikutnya. */
function server(attempts, { event = 'workflow_dispatch', pulls = [], during } = {}) {
  const state = { attempt: 1, posts: 0, waits: [] }
  return {
    state,
    log: () => {},
    wait: async (minutes) => { state.waits.push(minutes); during?.(state) },
    api: async (path, method) => {
      if (method === 'POST') { state.posts++; state.attempt++; return null }
      if (path.includes('/jobs')) return { jobs: attempts[Math.min(state.attempt, attempts.length) - 1] }
      if (path.startsWith('commits/')) return pulls
      return { status: 'completed', run_attempt: state.attempt, event, head_sha: 'a' }
    },
  }
}

test('retries until a runner is found', async () => {
  const s = server([[unstarted, unstarted], [good, unstarted], [good, good]])
  assert.equal(await supervise('1', s), 'ok')
  assert.equal(s.state.posts, 2)
  assert.deepEqual(s.state.waits.filter((m) => m > 1), delays.slice(0, 2))
})

test('stops at a real failure, at the limit, and for an older commit', async () => {
  const real = server([[unstarted], [broken]])
  assert.equal(await supervise('1', real), 'failed')
  assert.equal(real.state.posts, 1)
  const never = server([[unstarted]])
  assert.equal(await supervise('1', never), 'gave-up')
  assert.equal(never.state.posts, delays.length)
  const old = server([[unstarted]], { event: 'pull_request', pulls: [{ state: 'open', head: { sha: 'b' } }] })
  assert.equal(await supervise('1', old), 'outdated')
  assert.equal(old.state.posts, 0)
})

test('does not rerun on top of a manual rerun', async () => {
  const s = server([[unstarted], [good]], { during: (state) => { if (state.attempt === 1) state.attempt = 2 } })
  assert.equal(await supervise('1', s), 'ok')
  assert.equal(s.state.posts, 0)
})
