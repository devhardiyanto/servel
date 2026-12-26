// node --test "src/editor/tests/*.test.mjs"
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { applyTextEdits, lineEditsToTextEdits, minimalChange, previewLines, trimCommon, workspaceEditFiles } from '../edits.ts'

const e = (l1, c1, l2, c2, newText) => ({ range: { start: { line: l1, character: c1 }, end: { line: l2, character: c2 } }, newText })

test('applies LSP edits from the end', () => {
  const text = 'class User {\n  user() { return $user }\n}\n'
  assert.equal(applyTextEdits(text, [e(0, 6, 0, 10, 'Account'), e(1, 2, 1, 6, 'account')]), 'class Account {\n  account() { return $user }\n}\n')
  assert.equal(applyTextEdits('a\nb', [e(5, 0, 5, 0, '!')]), 'a\nb!')
  assert.equal(applyTextEdits('ab', [e(0, 0, 0, 0, 'x\r\ny')]), 'x\nyab')
  // Emoji: posisi UTF-16.
  assert.equal(applyTextEdits('😀ab', [e(0, 2, 0, 3, 'X')]), '😀Xb')
})

test('search replace skips changed lines', () => {
  const text = 'foo bar foo\nbaz'
  const { edits, skipped } = lineEditsToTextEdits(text, [
    { line: 0, from: 0, to: 3, found: 'foo', text: 'qux' },
    { line: 0, from: 8, to: 11, found: 'foo', text: 'qux' },
    { line: 1, from: 0, to: 3, found: 'foo', text: 'qux' },
  ])
  assert.equal(skipped, 1)
  assert.equal(applyTextEdits(text, edits), 'qux bar qux\nbaz')
})

test('preview per line', () => {
  const p = previewLines('a b a\nc', [e(0, 0, 0, 1, 'x'), e(0, 4, 0, 5, 'x')])
  assert.deepEqual(p, [{ line: 0, before: 'a b a', after: 'x b x' }])
})

test('workspace edits from changes and documentChanges', () => {
  const r = workspaceEditFiles({ changes: { 'file:///a': [e(0, 0, 0, 1, 'x')], 'file:///b': [] } })
  assert.deepEqual(r.files.map((f) => f.uri), ['file:///a'])
  const d = workspaceEditFiles({ documentChanges: [
    { textDocument: { uri: 'file:///a', version: 1 }, edits: [e(0, 0, 0, 1, 'x')] },
    { kind: 'rename', oldUri: 'file:///a', newUri: 'file:///c' },
    { textDocument: { uri: 'file:///a', version: 1 }, edits: [e(1, 0, 1, 1, 'y')] },
  ] })
  assert.equal(d.skipped, 1)
  assert.equal(d.files[0].edits.length, 2)
  assert.deepEqual(workspaceEditFiles(null), { files: [], skipped: 0 })
})

test('minimal change keeps common ends', () => {
  assert.deepEqual(minimalChange('a  =1;\n', 'a = 1;\n'), { from: 2, to: 4, insert: '= ' })
  assert.equal(minimalChange('x', 'x'), null)
  const c = minimalChange('aaa', 'aa')
  assert.equal('aaa'.slice(0, c.from) + c.insert + 'aaa'.slice(c.to), 'aa')
})

test('long lines are cut before the change', () => {
  assert.deepEqual(trimCommon('  use A;', '  use B;'), { before: 'use A;', after: 'use B;' })
  const head = 'x'.repeat(60)
  assert.deepEqual(trimCommon(`${head}old;`, `${head}new;`), { before: `…${'x'.repeat(24)}old;`, after: `…${'x'.repeat(24)}new;` })
})
