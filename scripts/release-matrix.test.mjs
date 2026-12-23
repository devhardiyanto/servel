import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { matrix, platforms } from './release-matrix.mjs'

test('a release builds every platform, a repair builds one', () => {
  assert.equal(matrix().include.length, 4)
  assert.deepEqual(matrix('x86_64-apple-darwin').include, [{ os: 'macos-26-intel', 'rust-target': 'x86_64-apple-darwin' }])
  assert.throws(() => matrix('arm'), /Unknown target/)
})

test('pull requests build on the same machines as releases', () => {
  const build = readFileSync(new URL('../.github/workflows/build.yml', import.meta.url), 'utf8')
  for (const p of platforms) assert.match(build, new RegExp(`- os: ${p.os}\\n\\s+rust-target: ${p['rust-target']}`))
})

test('the workflow offers every target', () => {
  const release = readFileSync(new URL('../.github/workflows/release.yml', import.meta.url), 'utf8')
  for (const p of platforms) assert.ok(release.includes(`          - ${p['rust-target']}\n`), p['rust-target'])
})
