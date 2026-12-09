// Uji Quick Open KE1 K2: `node --test "src/editor/tests/*.test.mjs"`.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { PREFIXES, hitLabel, matchWords, quickMode } from '../quickModes.ts'

test('prefix modes', () => {
  assert.equal(quickMode(''), 'empty')
  assert.equal(quickMode('?'), 'help')
  assert.equal(quickMode('%invoice'), 'text')
  assert.equal(quickMode('k restart'), 'kova')
  assert.equal(quickMode('k '), 'kova')
  // `k` sendiri dan nama file yang diawali k tetap mencari file.
  assert.equal(quickMode('k'), null)
  assert.equal(quickMode('kernel'), null)
  assert.equal(quickMode('>save'), null)
  assert.equal(quickMode('@store'), null)
  assert.equal(quickMode(':12'), null)
})

test('prefix list keeps the existing prefixes', () => {
  assert.deepEqual(PREFIXES.map((p) => p.prefix), ['', '>', '%', '@', ':', 'k'])
  assert.equal(PREFIXES.find((p) => p.prefix === 'k').insert, 'k ')
})

test('word match and hit label', () => {
  assert.ok(matchWords('restart acme', 'Restart dev server acme-api · running'))
  assert.ok(matchWords('', 'anything'))
  assert.ok(!matchWords('stop shop', 'Restart dev server acme-api'))
  assert.equal(hitLabel({ preview: '   $invoices = Invoice::latest()->get();  ' }), '$invoices = Invoice::latest()->get();')
  assert.equal(hitLabel({ preview: 'x'.repeat(200) }, 10), 'xxxxxxxxx…')
})
